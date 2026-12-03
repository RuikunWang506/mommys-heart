import re
JAMES = "u-06c45d188009454f"
def section(name, fn):
    log(f"=== {name}")
    try: fn()
    except Exception as e:
        import traceback; log(f"SECTION FAILED {name}: " + traceback.format_exc()[-1200:])
        try: shot(page, "fail_" + name)
        except Exception: pass
cats = lambda: sql(f"SELECT string_agg(cc.name, ', ' ORDER BY cc.name) FROM contacts c JOIN contact_category_assignments a ON a.contact_id=c.id JOIN contact_categories cc ON cc.id=a.category_id WHERE c.user_id='{JAMES}'")
# Put James back in the queue as a pending application, with his specialty categories cleared,
# so approval has to file them again.
sql(f"UPDATE volunteers SET status='pending', decided_by=NULL, decided_by_name='', decided_at=NULL WHERE user_id='{JAMES}'")
sql(f"DELETE FROM contact_category_assignments WHERE contact_id='ct-{JAMES}' AND category_id LIKE 'cc-v%'")
cats()
def queue_approve():
    login(page, "admin@mommysheart.org", "admin123")
    page.goto(BASE + "/admin/users"); settle(page)
    snap(page, "queue")
    page.get_by_role("heading", name="Volunteer applications").scroll_into_view_if_needed()
    shot(page, "queue_areas", full=False)
    page.get_by_role("button", name="Approve", exact=True).first.click(); settle(page); page.wait_for_timeout(1500)
    shot(page, "queue_after_approve", full=False)
    sql(f"SELECT status, specialties FROM volunteers WHERE user_id='{JAMES}'"); cats()
section("queue_approve", queue_approve)
