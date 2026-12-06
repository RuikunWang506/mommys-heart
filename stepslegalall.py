import re
login(page, "admin@mommysheart.org", "admin123")
page.goto(BASE + "/contacts/mail"); settle(page)
page.get_by_text("Categories and tags").first.click(); page.wait_for_timeout(500)
labels = [t.strip() for t in page.locator("label").all_inner_texts() if t.strip()]
log("mail (all) labels: " + str([l for l in labels if l.endswith("(all)")]))
log("mail (general) labels: " + str([l for l in labels if l.endswith("(general)")]))
page.get_by_role("searchbox", name="Find a category").first.scroll_into_view_if_needed()
shot(page, "mail_picker_all", full=False)
# Ticking "Vendor (all)" should match every vendor, including ones filed only under a subcategory.
vendor = page.get_by_text("Vendor (all)", exact=True).first
vendor.click(); page.wait_for_timeout(300)
page.get_by_role("button", name=re.compile("^(Apply|Search|Find)")).first.click(); settle(page); page.wait_for_timeout(1500)
body = page.inner_text("body")
m = re.search(r"\d+ (matching )?(recipients?|contacts?)[^\n]*", body)
log("after Vendor (all): " + (m.group(0) if m else body[:300].replace("\n", " ")))
sql("SELECT count(DISTINCT a.contact_id) FROM contact_category_assignments a JOIN contact_categories c ON c.id = a.category_id WHERE c.name = 'Vendor' AND c.parent_id IS NULL")
shot(page, "mail_vendor_all_applied", full=False)
# The filing picker on a contact keeps "(general)".
cid = sql("SELECT id FROM contacts WHERE NOT archived AND user_id IS NULL ORDER BY id LIMIT 1").splitlines()[-1].strip()
page.goto(BASE + f"/contacts/{cid}"); settle(page); page.wait_for_timeout(1500)
page.get_by_role("button", name="Edit categories").click(); page.wait_for_timeout(600)
labels = [t.strip() for t in page.locator("label").all_inner_texts() if t.strip()]
log("edit categories (general): " + str([l for l in labels if l.endswith("(general)")][:5]) + " ; (all): " + str([l for l in labels if l.endswith("(all)")][:5]))
