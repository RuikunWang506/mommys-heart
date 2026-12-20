# Fictional demo data only. Checks "Show more" in the case-team volunteer picker.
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

def footer_text():
    box = page.get_by_role("group", name="Volunteers to add")
    return box.locator("xpath=following-sibling::*[1]").inner_text()

def pshot(name):
    el = page.get_by_role("group", name="Volunteers to add").locator("xpath=..")
    el.scroll_into_view_if_needed(); page.wait_for_timeout(300)
    shot(page, name, el=el)

def rows():
    return page.get_by_role("group", name="Volunteers to add").locator("label").count()

def open_picker():
    page.goto(BASE + "/cases?case=c-1&tab=overview"); settle(page); page.wait_for_timeout(2500)
    page.get_by_role("button", name="Edit case team").click()
    page.get_by_text("Add people").wait_for(timeout=15000)
    page.wait_for_timeout(2500)

def setup():
    admin()
    sql("INSERT INTO users (id, first_name, last_name, email, password_hash, role) "
        "SELECT 'tv-' || g, 'Test', 'Volunteer ' || lpad(g::text, 2, '0'), 'tv' || g || '@example.org', 'x', 'volunteer' "
        "FROM generate_series(1, 40) g ON CONFLICT DO NOTHING")
    log("assignable total: " + sql("SELECT count(*) FROM users WHERE role IN ('volunteer','operations_admin')"))

def first_page():
    open_picker()
    pshot("picker_first_page")
    log(f"rows: {rows()}")
    log("footer: " + footer_text())
    snap(page, "picker_first_page")

def show_more():
    page.get_by_role("button", name="Show more").click()
    page.wait_for_timeout(2500)
    log(f"rows after show more: {rows()}")
    log("footer after show more: " + footer_text())
    page.get_by_role("group", name="Volunteers to add").evaluate("e => e.scrollTop = e.scrollHeight")
    pshot("picker_after_show_more")
    n = 0
    while page.get_by_role("button", name="Show more").count() and n < 5:
        page.get_by_role("button", name="Show more").click(); page.wait_for_timeout(2000); n += 1
    log(f"rows after loading all: {rows()} (extra clicks {n})")
    log("footer after all: " + footer_text())
    pshot("picker_all_loaded")

def add_from_later_page():
    last = page.get_by_role("group", name="Volunteers to add").locator("label", has_text="Volunteer 40")
    log(f"Volunteer 40 visible: {last.count()}")
    last.locator("input[type=checkbox]").check()
    page.get_by_role("button", name="Add 1 person").click()
    page.wait_for_timeout(1000)
    log("Volunteer 40 still in picker: " + str(page.get_by_role("group", name="Volunteers to add").locator("label", has_text="Volunteer 40").count()))
    page.get_by_text("Add people").scroll_into_view_if_needed(); shot(page, "added_volunteer_40", full=False)

def search_paging():
    box = page.get_by_placeholder("Name or email")
    box.fill("Test Volunteer"); page.wait_for_timeout(2500)
    log(f"search 'Test Volunteer' rows: {rows()} footer: " + footer_text())
    pshot("search_many")
    if page.get_by_role("button", name="Show more").count():
        page.get_by_role("button", name="Show more").click(); page.wait_for_timeout(2500)
        log(f"search show more rows: {rows()} footer: " + footer_text())
    box.fill("Volunteer 07"); page.wait_for_timeout(2500)
    log(f"search 'Volunteer 07' rows: {rows()} show more buttons: {page.get_by_role('button', name='Show more').count()}")
    try: log("footer: " + footer_text())
    except Exception as e: log("footer read: " + str(e)[:200])
    pshot("search_one")

def few_people():
    sql("DELETE FROM users WHERE id LIKE 'tv-%'")
    open_picker()
    log(f"few people rows: {rows()} show more buttons: {page.get_by_role('button', name='Show more').count()}")
    log("count line present in picker: " + str(page.get_by_role("group", name="Volunteers to add").locator("xpath=..").get_by_text("Showing").count()))
    pshot("few_people")

section("setup", setup)
section("first_page", first_page)
section("show_more", show_more)
section("add_from_later_page", add_from_later_page)
section("search_paging", search_paging)
section("few_people", few_people)
