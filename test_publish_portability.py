"""Only synthetic, per-test files and ephemeral loopback listeners. No live reports."""
import ctypes
import errno
import json
import os
from pathlib import Path
import socket
import stat
import tempfile
import threading
import unittest
from unittest.mock import patch

import report
from serve import Handler, RuntimeServer


class Publication(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory(prefix="Dot 空格 fixture ")
        self.addCleanup(self.tmp.cleanup)
        self.dst = Path(self.tmp.name) / "status.json"

    def test_first_publish_wins_against_stale_initialize(self):
        # Force precisely the first-run race. After initialize saw no path
        # but before it installs, let a real publisher install its full snapshot.
        original = report.write_atomic
        real = {"phase": "真实任务🪐", "schema": report.SCHEMA}
        def interleaved(path, initial_value, **kwargs):
            original(path, real)
            return original(path, initial_value, **kwargs)
        with patch.object(report, "write_atomic", interleaved):
            report.initialize(self.dst)
        self.assertEqual(json.loads(self.dst.read_bytes()), real)
        self.assertFalse(list(self.dst.parent.glob(".status-*.tmp")))

    def test_first_init_then_publish(self):
        report.initialize(self.dst)
        self.assertFalse(json.loads(self.dst.read_bytes())["dotRelayVerified"])
        new = {"phase": "随后发布🌎"}
        report.write_atomic(self.dst, new)
        report.initialize(self.dst)
        self.assertEqual(json.loads(self.dst.read_bytes()), new)
        if os.name != "nt":
            self.assertEqual(stat.S_IMODE(self.dst.stat().st_mode), 0o600)

    def test_transient_sharing_failure_retries_only_atomic_replace(self):
        old, new = {"phase":"old"}, {"phase":"new"}
        report.write_atomic(self.dst, old)
        before = self.dst.read_bytes()
        original = os.replace
        calls = []
        def replace(tmp, path):
            self.assertEqual(path.read_bytes(), before)
            self.assertEqual(json.loads(Path(tmp).read_bytes()), new)
            calls.append(tmp)
            if len(calls) <= 3:
                exc = PermissionError(errno.EACCES,"fixture")
                exc.winerror = (5, 32, 33)[len(calls)-1]
                raise exc
            original(tmp,path)
        with patch.object(os,"replace",replace), patch.object(report.time,"sleep") as sleep:
            report.write_atomic(self.dst, new)
        self.assertEqual((len(calls),len(set(calls)),sleep.call_count),(4,1,3))
        self.assertEqual(json.loads(self.dst.read_bytes()), new)

    def test_no_acl_bypass_or_partial_on_exhaustion(self):
        report.write_atomic(self.dst, {"phase":"old"})
        before = self.dst.read_bytes()
        for we, attempts in [(5,5),(32,5),(33,5),(112,1)]:
            exc=PermissionError(errno.EACCES,"fixture")
            exc.winerror=we
            with patch.object(os,"replace",side_effect=exc) as replace, patch.object(report.time,"sleep"):
                with self.assertRaises(OSError): report.write_atomic(self.dst, {"phase":"no"})
                self.assertEqual(replace.call_count,attempts)
            self.assertEqual(self.dst.read_bytes(),before)
            self.assertFalse(list(self.dst.parent.glob(".status-*.tmp")))

    def test_symlink_destination_untouched(self):
        target = self.dst.parent / "unrelated.fixture"
        target.write_bytes(b"unchanged")
        try: self.dst.symlink_to(target)
        except (OSError, NotImplementedError): self.skipTest("fixture symlink privilege not available")
        for submit in (lambda:report.initialize(self.dst),lambda:report.write_atomic(self.dst,{})):
            with self.assertRaises(ValueError): submit()
        self.assertEqual(target.read_bytes(),b"unchanged")
        self.assertTrue(self.dst.is_symlink())

    @unittest.skipUnless(os.name == "nt","requires a real Windows file-sharing implementation")
    def test_windows_release_reader_then_replace(self):
        # CPython FileIO on Windows can hold its opened file without share-delete.
        # Use explicit Win32 sharing flags so this is independent of CRT defaults.
        from ctypes import wintypes as w
        kernel=ctypes.WinDLL("kernel32",use_last_error=True)
        create=kernel.CreateFileW;create.argtypes=[w.LPCWSTR,w.DWORD,w.DWORD,w.LPVOID,w.DWORD,w.DWORD,w.HANDLE];create.restype=w.HANDLE
        close=kernel.CloseHandle;close.argtypes=[w.HANDLE];close.restype=w.BOOL
        report.write_atomic(self.dst, {"v":"old"})
        h=create(str(self.dst),0x80000000,1|2,None,3,0,None)
        self.assertNotEqual(h,ctypes.c_void_p(-1).value)
        # Release exactly after first temporary refusal, allowing deterministic
        # second replace instead of depending on a CI timer/sleep race.
        released=[]
        def release(delay):
            if not released:close(h);released.append(True)
        try:
            with patch.object(report.time,"sleep",release): report.write_atomic(self.dst,{"v":"new"})
            self.assertTrue(released)
            self.assertEqual(json.loads(self.dst.read_bytes()),{"v":"new"})
        finally:
            if not released:close(h)


class Listen(unittest.TestCase):
    def test_one_listener_per_port_then_rebind(self):
        with RuntimeServer(("127.0.0.1",0),Handler) as first:
            port=first.server_port
            if os.name=="nt":
                self.assertTrue(first.socket.getsockopt(socket.SOL_SOCKET,socket.SO_EXCLUSIVEADDRUSE))
                self.assertFalse(first.socket.getsockopt(socket.SOL_SOCKET,socket.SO_REUSEADDR))
            with self.assertRaises(OSError):
                with RuntimeServer(("127.0.0.1",port),Handler):pass
        with RuntimeServer(("127.0.0.1",port),Handler) as new:
            self.assertEqual(new.server_port,port)


if __name__=="__main__":unittest.main()
