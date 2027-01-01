"""Offline tests in a temp copy. No real account, provider, or task data."""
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
            self.assertEqual(first["mainEnvironment"],"unknown")
            self.assertIsNone(first["maxConcurrentAgents"])
            self.assertEqual(self.publish(dict(SAMPLE,mainEnvironment="local")).returncode,0)
            next_state=self.event(stream)
            self.assertEqual(next_state["mainEnvironment"],"local")
            self.assertTrue(next_state["dotRelayVerified"])
            self.assertEqual(next_state["agents"][0]["state"],"running")
            done=dict(SAMPLE,taskState="complete",agents=[dict(SAMPLE["agents"][0],state="complete")],findings=["Test result"])
            self.assertEqual(self.publish(done).returncode,0)
            last=self.event(stream)
            self.assertEqual(last["taskState"],"complete")
            self.assertEqual(last["findings"],["Test result"])
    def test_first_dispatch_metadata_fields_present_without_guessing(self):
        fixture = dict(SAMPLE, agents=[
            {"name":"Selected local", "state":"running", "model":"Test model", "effort":"Test effort", "environment":"local"},
            {"name":"Unknown", "state":"running", "environment":None},
        ])
        self.assertEqual(self.publish(fixture).returncode, 0)
        with self.get() as response: rows = json.load(response)["agents"]
        self.assertEqual((rows[0]["model"], rows[0]["effort"], rows[0]["environment"]), ("Test model", "Test effort", "local"))
        self.assertEqual((rows[1]["model"], rows[1]["effort"], rows[1]["environment"]), ("", "", "unknown"))

    def test_malformed_report_does_not_change_state(self):
        self.assertEqual(self.publish(SAMPLE).returncode,0)
        before=(self.root/"status.json").read_bytes()
        for bad in (dict(SAMPLE,api_key="invalid"),dict(SAMPLE,maxConcurrentAgents=-1),dict(SAMPLE,taskState="invented"),dict(SAMPLE,mainEnvironment="invented")):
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
    def test_default_and_explicit_v1_share_one_real_reporter(self):
        second=subprocess.Popen([sys.executable,"serve.py","--view","v1","--port","0"],cwd=self.root,
                                stdout=subprocess.PIPE,stderr=subprocess.PIPE,text=True)
        try:
            url=second.stdout.readline().strip().split("Dot Runtime: ",1)[1].rstrip("/")
            with self.opener.open(url+"/",timeout=5) as r:
                self.assertEqual(r.read(),(self.root/"index.html").read_bytes())
            with self.get("/") as r:
                self.assertEqual(r.read(),(self.root/"index.html").read_bytes())
            with self.get("/events") as default_view,self.opener.open(url+"/events",timeout=5) as v1:
                self.assertEqual(self.event(v1),self.event(default_view))
                self.assertEqual(self.publish(SAMPLE).returncode,0)
                self.assertEqual(self.event(v1),self.event(default_view))
        finally:
            second.terminate();second.wait(timeout=5);second.stdout.close();second.stderr.close()

    def test_standalone_only_has_classic_v1(self):
        with self.get("/") as r: ui = r.read()
        self.assertIn(b'id="cards"',ui)
        self.assertNotIn(b'id="agent-links"',ui)
        self.assertNotIn(b'id="galaxy-svg"',ui)
        self.assertFalse((self.root/"classic.html").exists())
        result = subprocess.run([sys.executable,"serve.py","--view","v2","--port","0"],cwd=self.root,capture_output=True,timeout=5)
        self.assertEqual(result.returncode, 2)

    def test_no_replay_when_reader_reconnects(self):
        self.assertEqual(self.publish(SAMPLE).returncode,0)
        with self.get("/events") as stream:old=self.event(stream)
        with self.get("/events") as stream:again=self.event(stream)
        self.assertEqual(old,again)
if __name__=="__main__":unittest.main()
