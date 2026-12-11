# Fictional demo data only; emails go to a local mock, never out.
import struct, zlib, glob, json
def section(name, fn):
    log(f"=== {name}")
    try: fn()
    except Exception as e:
        import traceback; log(f"SECTION FAILED {name}: " + traceback.format_exc()[-1500:])
        try: shot(page, "fail_" + name, full=False)
        except Exception: pass
def admin():
    for _ in range(3):
        login(page, "admin@mommysheart.org", "admin123")
        if "/login" not in page.url: return
        page.wait_for_timeout(3000)
def png(w, h, rgb):
    raw = b"".join(b"\x00" + bytes(rgb) * w for _ in range(h))
    def chunk(t, d): return struct.pack(">I", len(d)) + t + d + struct.pack(">I", zlib.crc32(t + d) & 0xffffffff)
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 2, 0, 0, 0)) + chunk(b"IDAT", zlib.compress(raw)) + chunk(b"IEND", b"")
GIF = bytes.fromhex("47494638396101000100800000ffffff00000021f90401000000002c00000000010001000002024401003b")
urls = {}
page.on("request", lambda r: urls.setdefault("start", r.url) if "/api/start_contact_mail_task" in r.url else None)
dialogs = []
def on_dialog(d):
    dialogs.append(d.message); log("DIALOG: " + d.message.replace("\n", " | ")); d.accept()
page.on("dialog", on_dialog)
admin()

def compose(subject):
    page.goto(BASE + "/contacts/mail"); settle(page); page.wait_for_timeout(2500)
    boxes = page.locator("main input.h-4.w-4[type=checkbox]")
    log(f"contact checkboxes: {boxes.count()}")
    boxes.nth(0).check(); boxes.nth(1).check()
    page.get_by_label("Subject").fill(subject)
    page.get_by_label("Message").fill("Hello,\n\nThis is a test message about the holiday event.\n\nThank you")

def images():
    compose("Holiday event photos")
    inp = page.locator("#mail-image-file")
    inp.set_input_files(files=[{"name": "banner.png", "mimeType": "image/png", "buffer": png(1200, 300, (200, 30, 90))}])
    page.wait_for_timeout(2500)
    inp.set_input_files(files=[{"name": "dot.gif", "mimeType": "image/gif", "buffer": GIF}])
    page.wait_for_timeout(2500)
    inp.set_input_files(files=[{"name": "notes.png", "mimeType": "image/png", "buffer": b"not really an image"}])
    page.wait_for_timeout(2500)
    alert = page.locator("[role=alert]")
    log("alerts: " + " / ".join(alert.all_inner_texts()))
    inp.set_input_files(files=[{"name": "flyer.png", "mimeType": "image/png", "buffer": png(400, 400, (20, 120, 200))}])
    page.wait_for_timeout(2500)
    log("list: " + page.get_by_text("Images (optional)").locator("..").inner_text().replace("\n", " | "))
    log("add button visible at 3: " + str(page.locator("#mail-image-file").count()))
    shot(page, "images_added", full=False, el=page.get_by_text("Images (optional)").locator("..").locator(".."))
    page.get_by_role("button", name="Remove dot.gif").click(); page.wait_for_timeout(1500)
    log("after remove: " + page.get_by_text("Images (optional)").locator("..").inner_text().replace("\n", " | "))
    log("db unsent images: " + sql("SELECT file_name || ' ' || content_type || ' ' || length(data) || ' task=' || coalesce(task_id,'none') FROM contact_mail_images ORDER BY created_at"))
    page.get_by_role("button", name="Start mail task").click()
    page.wait_for_timeout(8000); settle(page)
    shot(page, "after_start", full=False)
    log("db after send: " + sql("SELECT file_name || ' ord=' || ord || ' task=' || coalesce(task_id,'none') FROM contact_mail_images ORDER BY created_at"))
    log("task: " + sql("SELECT status || ' accepted=' || accepted_count || ' failed=' || failed_count FROM contact_mail_tasks ORDER BY created_at DESC LIMIT 1"))
    log("images list after start: " + page.get_by_text("Images (optional)").locator("..").inner_text().replace("\n", " | "))
    for f in sorted(glob.glob("/tmp/uo/acs_requests/*.json")):
        d = json.load(open(f)); b = d["body"]
        log(f"ACS {f}: path={d['path']} recipients={json.dumps(b['recipients'])[:200]}")
        log("  attachments=" + json.dumps(b.get("attachments")))
        html = b["content"]["html"]; i = html.find("<img src=\"cid:")
        log("  html imgs: " + str([html[j:j+200] for j in [k for k in range(len(html)) if html.startswith('<img src="cid:', k)]]))
        log("  plain end: " + repr(b["content"]["plainText"][-60:]))
section("images", images)

def reuse():
    # An image already sent can't be attached to a second send.
    iid = sql("SELECT id FROM contact_mail_images WHERE task_id IS NOT NULL LIMIT 1")
    log("start url: " + urls.get("start", "?"))
    r = page.request.post(urls.get("start", BASE + "/api/start_contact_mail_task"), data=json.dumps({"selection": {"all_matching": False, "filters": {"query": "", "category_ids": [], "contact_type": None, "organization_id": ""}, "contact_ids": [sql("SELECT id FROM contacts WHERE email <> '' LIMIT 1")], "excluded_contact_ids": []}, "subject": "Reuse", "body": "x", "image_ids": [iid]}), headers={"Content-Type": "application/json"})
    log(f"reuse sent image -> HTTP {r.status}: {r.text()[:200]}")
section("reuse", reuse)
