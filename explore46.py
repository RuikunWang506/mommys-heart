sql("SELECT u.email, v.status, v.volunteer_role, v.skills_focus, v.specialties, v.agreement_signed FROM volunteers v JOIN users u ON u.id=v.user_id")
sql("SELECT id, name, parent_id FROM contact_categories WHERE id LIKE 'cc-v%' ORDER BY ord")
login(page, "admin@mommysheart.org", "admin123")
snap(page, "after_login")
for path in ["/profile", "/admin/users", "/contacts"]:
    page.goto(BASE + path); settle(page); snap(page, path.strip("/").replace("/", "_") or "root"); shot(page, path.strip("/").replace("/", "_"))
login(page, "dana@mommysheart.org", "volunteer123")
page.goto(BASE + "/profile"); settle(page); snap(page, "dana_profile"); shot(page, "dana_profile")
page.goto(BASE + "/volunteer-agreement"); settle(page); snap(page, "dana_agreement")
