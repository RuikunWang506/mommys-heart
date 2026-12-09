# Stand-in for Azure OpenAI chat completions: logs each request, answers with JSON
# that cites records actually present in the request.
import json, re, os, sys
from http.server import BaseHTTPRequestHandler, HTTPServer
OUT = "/tmp/uo/ai_requests"; os.makedirs(OUT, exist_ok=True)
n = [0]
class H(BaseHTTPRequestHandler):
    def do_POST(self):
        body = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
        n[0] += 1
        with open(f"{OUT}/{n[0]:02d}.json", "w") as f: json.dump(body, f, indent=1)
        if "messages" not in body:
            self.send_response(404); self.end_headers(); return
        system = body["messages"][0]["content"]; user = body["messages"][1]["content"]
        ids = [i for i in re.findall(r"<<<RECORD (\w+)>>>", user) if i != "id"]
        docs = [i for i in ids if i.startswith("d")]; guide = [i for i in ids if i.startswith("g")]
        case = [i for i in ids if not i.startswith("g")]
        first = docs[0] if docs else case[0]
        if system.startswith("You write the AI Case Summary"):
            content = {"needs_goals": [{"text": "The client wants a stable custody arrangement.", "sources": [case[0]]}],
                       "background": [{"text": "The uploaded court order sets a hearing.", "sources": [first]}],
                       "current_status": [], "done_so_far": [], "recent_developments": [],
                       "missing_conflicting": [], "still_needed": [],
                       "professional_eye": [{"text": "Check the uploaded order's terms.", "sources": [first, "g1"]}]}
        else:
            why = [{"fact": "The uploaded order shows the parties are married.", "kind": "case_record", "sources": [first]}]
            if guide:
                why.append({"fact": "The guide gives the usual filing for this situation.", "kind": "guide", "sources": [guide[0]]})
            content = {"actions": [
                {"title": "Prepare the custody filing named in the guide", "client_need_quote": "", "need_source": case[0],
                 "step": "Draft the filing for attorney review.", "why": why, "priority": "high",
                 "priority_reason": "A hearing is set.", "area": "legal", "required_reviewer_role": "Supervising attorney",
                 "deadline_note": "None recorded", "suggested_follow_up": "Within 5 business days of approval",
                 "eligibility": [], "clarify": ["Confirm the marriage certificate."], "documents": ["Marriage certificate"],
                 "team_assignments": [{"role": "Case lead", "task": "Gather documents."}]},
                {"title": "Check in with the client", "client_need_quote": "", "need_source": case[0], "step": "Call the client.",
                 "why": [{"fact": "Case records show the case is open.", "kind": "case_record", "sources": [case[0]]}],
                 "priority": "medium", "priority_reason": "Routine.", "area": "other", "required_reviewer_role": "Case lead",
                 "deadline_note": "None recorded", "suggested_follow_up": "This week", "eligibility": [], "clarify": [],
                 "documents": [], "team_assignments": [{"role": "Case lead", "task": "Call."}]}]}
            if guide:
                # Cites the guide alone (mislabelled as a case record): the app must drop it.
                content["actions"].append({"title": "Guide-only step that must be dropped", "client_need_quote": "",
                    "need_source": case[0], "step": "File something.", "priority": "low", "priority_reason": "Test.",
                    "why": [{"fact": "The guide says so.", "kind": "case_record", "sources": [guide[0]]}],
                    "area": "legal", "required_reviewer_role": "Supervising attorney", "deadline_note": "None recorded",
                    "suggested_follow_up": "This week", "eligibility": [], "clarify": [], "documents": [],
                    "team_assignments": [{"role": "Case lead", "task": "x"}]})
        reply = {"model": "mock-model", "choices": [{"message": {"content": json.dumps(content)}, "finish_reason": "stop"}]}
        data = json.dumps(reply).encode()
        self.send_response(200); self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(data))); self.end_headers(); self.wfile.write(data)
    def log_message(self, *a): pass
HTTPServer(("127.0.0.1", 9911), H).serve_forever()
