"""Offline tests in a temp copy. No real account, provider, or task data."""
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import time
import unittest
import urllib.request
import urllib.error

ROOT=Path(__file__).resolve().parent
SAMPLE={"schema":"dot-runtime-status-v1","project":"Test fixture","phase":"Fixture only","taskState":"running",
        "maxConcurrentAgents":6,"realApiCalls":0,
        "agents":[{"name":"Fixture agent","environment":"cloud","state":"running","detail":"Synthetic test only"}],
        "findings":[]}
class RuntimeTest(unittest.TestCase):
    def setUp(self):
        self.t=tempfile.TemporaryDirectory()
        self.root=Path(self.t.name)
        for f in ("serve.py","report.py","index.html"):
            shutil.copy(ROOT/f,self.root/f)
        self.proc=subprocess.Popen([sys.executable,"serve.py","--port","0"],cwd=self.root,
                                   stdout=subprocess.PIPE,stderr=subprocess.PIPE,text=True)
        self.url=self.proc.stdout.readline().strip().split("Dot Runtime: ",1)[1]
        self.opener=urllib.request.build_opener(urllib.request.ProxyHandler({}))
    def tearDown(self):
        self.proc.terminate();self.proc.wait(timeout=5);self.proc.stdout.close();self.proc.stderr.close();self.t.cleanup()
    def get(self,path="/status.json",**kwargs):
        req=urllib.request.Request(self.url.rstrip("/")+path,**kwargs)
        return self.opener.open(req,timeout=5)
    def publish(self,data):
        return subprocess.run([sys.executable,"report.py","publish"],cwd=self.root,
                              input=json.dumps(data),capture_output=True,text=True,timeout=5)
    @staticmethod
    def event(stream):
        while True:
            line=stream.readline()
            if not line: raise RuntimeError("Event stream closed")
            if line.startswith(b"data: "):return json.loads(line[6:])
    def test_empty_and_updates(self):
        with self.get("/events") as stream:
            first=self.event(stream)
            self.assertFalse(first["dotRelayVerified"])
            self.assertEqual(first["agents"],[])
            self.assertIsNone(first["maxConcurrentAgents"])
            self.assertEqual(self.publish(SAMPLE).returncode,0)
            next_state=self.event(stream)
            self.assertTrue(next_state["dotRelayVerified"])
            self.assertEqual(next_state["agents"][0]["state"],"running")
            done=dict(SAMPLE,taskState="complete",agents=[dict(SAMPLE["agents"][0],state="complete")],findings=["Test result"])
            self.assertEqual(self.publish(done).returncode,0)
            last=self.event(stream)
            self.assertEqual(last["taskState"],"complete")
            self.assertEqual(last["findings"],["Test result"])
    def test_malformed_report_does_not_change_state(self):
        self.assertEqual(self.publish(SAMPLE).returncode,0)
        before=(self.root/"status.json").read_bytes()
        for bad in (dict(SAMPLE,api_key="invalid"),dict(SAMPLE,maxConcurrentAgents=-1),dict(SAMPLE,taskState="invented")):
            self.assertNotEqual(self.publish(bad).returncode,0)
            self.assertEqual((self.root/"status.json").read_bytes(),before)
    def test_http_boundaries(self):
        for path,kwargs,code in (
            ("/CONNECT.md",{},404),("/.git/config",{},404),
            ("/status.json",{"headers":{"Host":"outside.example"}},403),
            ("/status.json",{"method":"POST","data":b"{}"},405)):
            with self.assertRaises(urllib.error.HTTPError) as caught:self.get(path,**kwargs)
            self.assertEqual(caught.exception.code,code)
        with self.get("/") as response:
            self.assertIn("Dot Runtime",response.read().decode())
    def test_no_replay_when_reader_reconnects(self):
        self.assertEqual(self.publish(SAMPLE).returncode,0)
        with self.get("/events") as stream:old=self.event(stream)
        with self.get("/events") as stream:again=self.event(stream)
        self.assertEqual(old,again)
if __name__=="__main__":unittest.main()
