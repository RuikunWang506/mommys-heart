# Fictional demo data only; EMAIL_DRY_RUN keeps every send local.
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
dialogs = []
def on_dialog(d):
    dialogs.append(d.message); log("DIALOG: " + d.message.replace("\n", " | ")); d.accept()
page.on("dialog", on_dialog)
admin()
def send(subject):
    page.goto(BASE + "/contacts/mail"); settle(page); page.wait_for_timeout(2500)
    boxes = page.locator("main input.h-4.w-4[type=checkbox]")
    boxes.nth(0).check(); boxes.nth(1).check()
    page.get_by_label("Subject").fill(subject)
    page.get_by_label("Message").fill("Hello,\n\nA test message.\n\nThank you")
    page.get_by_role("button", name="Start mail task").click()
    page.wait_for_timeout(1500)
    log("notice: " + page.locator("main").inner_text()[:0])
    dlg = page.get_by_role("alertdialog")
    dlg.wait_for(timeout=20000)
    log("popup: " + dlg.inner_text().replace("\n", " | "))
    log("focused: " + page.evaluate("document.activeElement && document.activeElement.innerText"))
    shot(page, "popup_" + subject.replace(" ", "_"), full=False)
def first():
    send("Gala reminder")
    page.keyboard.press("Escape"); page.wait_for_timeout(800)
    log("popup gone after Escape: " + str(page.get_by_role("alertdialog").count() == 0))
section("first", first)
def second():
    send("Gala reminder")
    page.get_by_role("button", name="OK").click(); page.wait_for_timeout(800)
    log("popup gone after OK: " + str(page.get_by_role("alertdialog").count() == 0))
    log("reload shows no popup: ")
    page.reload(); settle(page); page.wait_for_timeout(5000)
    log("  " + str(page.get_by_role("alertdialog").count() == 0))
section("second", second)
log("dialog count: " + str(len(dialogs)))
