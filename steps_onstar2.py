# Fictional demo data only.
import re
for _ in range(3):
    login(page, "admin@mommysheart.org", "admin123")
    if "/login" not in page.url: break
    page.wait_for_timeout(3000)
for cid in ["c-1", "c-3", "c-5", "c-7"]:
    try:
        page.goto(BASE + f"/cases/{cid}/intake"); settle(page); page.wait_for_timeout(2500)
        links = page.locator("main a").evaluate_all("els => els.slice(0,4).map(e => e.innerText.trim() + ' -> ' + e.getAttribute('href'))")
        log(f"{cid} first links: {links}")
        back = page.get_by_role("link", name=re.compile("Back to the case"))
        if back.count():
            log(f"{cid} 'Back to the case' href: {back.first.get_attribute('href')}")
            back.first.click(); settle(page); page.wait_for_timeout(2000)
            log(f"{cid} after click: {page.url}; selected tab: {page.locator('[role=tab][aria-selected=true]').all_inner_texts()}")
            shot(page, f"back_{cid}", full=False)
    except Exception as e:
        log(f"{cid} failed: {e}")
