login(page, "admin@mommysheart.org", "admin123")
page.goto(BASE + "/contacts/mail"); settle(page)
page.get_by_text("Categories and tags").first.click(); page.wait_for_timeout(500)
labels = [t.strip() for t in page.locator("label").all_inner_texts() if t.strip()]
log("mail (general) labels: " + str([l for l in labels if l.endswith("(general)")]))
log("mail labels sample: " + str([l for l in labels if "Vendor" in l][:5]))
page.get_by_role("searchbox", name="Find a category").first.scroll_into_view_if_needed()
shot(page, "legal_mail_picker_open", full=False)
