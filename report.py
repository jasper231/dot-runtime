"""Validate and atomically publish observed Dot status. No network or credentials."""
import argparse
import datetime as dt
import json
import os
from pathlib import Path
import sys
import tempfile

ROOT = Path(__file__).resolve().parent
STATUS = ROOT / "status.json"
SCHEMA = "dot-runtime-status-v1"
MAX_BYTES = 128 * 1024
STATES = {"running", "complete", "error", "waiting", "blocked"}
TOP_TEXT = {"project", "projectEn", "phase", "phaseEn"}
AGENT_TEXT = {"name", "nameEn", "model", "modelEn", "effort", "effortEn",
              "location", "locationEn", "detail", "detailEn"}
def stamp():
    return dt.datetime.now(dt.timezone.utc).isoformat()
def blank():
    return {"schema": SCHEMA, "project": "Dot Runtime", "phase": "等待接入",
            "phaseEn": "Waiting for connection", "taskState": "waiting",
            "time": stamp(), "realApiCalls": None, "maxConcurrentAgents": None,
            "agents": [], "findings": [], "findingsEn": [],
            "dotStatusMode": "explicit-relay", "dotRelayVerified": False}
def short_text(value):
    if not isinstance(value, str) or len(value) > 1500 or any(ord(c) < 32 and c not in "\n\t" for c in value):
        raise ValueError("Invalid or oversized text field")
    return value
def count(value, upper):
    if value is None: return None
    if type(value) is not int or not 0 <= value <= upper: raise ValueError("Invalid count")
    return value
def validate(raw):
    if not isinstance(raw, dict): raise ValueError("Expected JSON object")
    if raw.get("schema") != SCHEMA: raise ValueError("Unsupported schema")
    fields = TOP_TEXT | {"schema", "taskState", "realApiCalls", "maxConcurrentAgents",
                         "agents", "findings", "findingsEn"}
    if set(raw) - fields: raise ValueError("Unexpected field; submit status summaries only")
    if raw.get("taskState") not in STATES: raise ValueError("Invalid task state")
    result = {k: short_text(raw[k]) for k in TOP_TEXT if k in raw}
    result["taskState"] = raw["taskState"]
    result["realApiCalls"] = count(raw.get("realApiCalls"), 1000000000)
    result["maxConcurrentAgents"] = count(raw.get("maxConcurrentAgents"), 128)
    if result["maxConcurrentAgents"] == 0: raise ValueError("Unknown limit must be null")
    agents=raw.get("agents")
    if not isinstance(agents,list) or len(agents)>128: raise ValueError("Invalid agents")
    out=[]
    for a in agents:
        if not isinstance(a,dict) or set(a)-AGENT_TEXT-{"state","environment"} or a.get("state") not in STATES:
            raise ValueError("Invalid agent row")
        if a.get("environment") not in (None,"mac","cloud","local","unknown"):
            raise ValueError("Invalid environment")
        item={k: short_text(a[k]) for k in AGENT_TEXT if k in a}
        if not item.get("name") and not item.get("nameEn"): raise ValueError("Missing agent name")
        item.update(state=a["state"],environment=a.get("environment","unknown"))
        out.append(item)
    result["agents"]=out
    if result["maxConcurrentAgents"] is not None and sum(a["state"]=="running" for a in out)>result["maxConcurrentAgents"]:
        raise ValueError("Active agents exceed asserted maximum")
    for key in ("findings","findingsEn"):
        val=raw.get(key,[])
        if not isinstance(val,list) or len(val)>128: raise ValueError("Invalid findings")
        result[key]=[short_text(x) for x in val]
    if result["findingsEn"] and len(result["findingsEn"])!=len(result["findings"]):
        raise ValueError("English findings must correspond to original findings")
    # This is a trusted local reporting contract, not a cloud subscription.
    now=stamp()
    result.update(schema=SCHEMA,time=now,dotStatusMode="explicit-relay",dotRelayVerified=True,dotHeartbeatAt=now)
    return result
def write_atomic(path, value):
    # Filesystem access is the authorization boundary. Reject symlink paths.
    if path.is_symlink(): raise ValueError("Refusing symbolic link")
    fd,tmp=tempfile.mkstemp(prefix=".status-",suffix=".tmp",dir=path.parent)
    try:
        with os.fdopen(fd,"w",encoding="utf-8") as f:
            json.dump(value,f,ensure_ascii=False,separators=(",",":")); f.flush();os.fsync(f.fileno())
        os.replace(tmp,path)
    finally:
        if os.path.exists(tmp): os.unlink(tmp)
def initialize(path=STATUS):
    if path.is_symlink(): raise ValueError("Refusing symbolic link")
    if not path.exists(): write_atomic(path,blank())
def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("command",choices=("init","publish"))
    a=parser.parse_args()
    try:
        if a.command=="init": initialize()
        else:
            payload=sys.stdin.buffer.read(MAX_BYTES+1)
            if len(payload)>MAX_BYTES: raise ValueError("Status payload too large")
            write_atomic(STATUS,validate(json.loads(payload)))
    except (ValueError,OSError) as e:
        print("Status rejected: "+str(e),file=sys.stderr);return 1
    print("Status ready" if a.command=="init" else "Status published")
    return 0
if __name__=="__main__": raise SystemExit(main())
