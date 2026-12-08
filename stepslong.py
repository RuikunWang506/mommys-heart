# Fictional data only.
CASE = sql("SELECT id FROM cases ORDER BY id LIMIT 1")
n = int(sql(f"SELECT coalesce(max(ord),0) FROM case_properties WHERE case_id = '{CASE}' AND visibility = 'volunteer_only'") or 0)
long_text = "Intake Summary\nClient Name: Sample Person. Intake Date: Jan 1. Type of contact: video call.\n\nHousing\nThe client reports she is staying with a relative and is looking for stable housing. " + ("She would like help with applications and childcare. " * 12) + "\n\nNext steps\nRefer to a housing advocate."
sql(f"INSERT INTO case_properties (case_id, visibility, ord, section, key, value) VALUES ('{CASE}', 'volunteer_only', {n+1}, 'Intake', 'Additional notes', $q${long_text}$q$)")
sql(f"INSERT INTO case_properties (case_id, visibility, ord, section, key, value) VALUES ('{CASE}', 'volunteer_only', {n+2}, 'Intake', 'Court 2', 'Family Court')")
sql(f"INSERT INTO case_properties (case_id, visibility, ord, section, key, value) VALUES ('{CASE}', 'volunteer_only', {n+3}, 'Intake', 'A fairly long field name that describes a hearing location in detail', 'Springfield family court, part 3')")
login(page, "admin@mommysheart.org", "admin123")
if "/login" in page.url:
    page.wait_for_timeout(3000); login(page, "admin@mommysheart.org", "admin123")
page.goto(BASE + f"/cases?case={CASE}"); settle(page); page.wait_for_timeout(1500)
for key in ["Additional notes", "Court 2", "A fairly long field name that describes a hearing location in detail"]:
    label = page.get_by_text(key, exact=True).first
    label.scroll_into_view_if_needed()
    info = label.evaluate("""el => { const row = el.parentElement; const v = row.children[1];
        const r = el.getBoundingClientRect(); const vr = v.getBoundingClientRect(); const cs = getComputedStyle(v);
        return {labelWidth: Math.round(r.width), labelHeight: Math.round(r.height), rowDir: getComputedStyle(row).flexDirection,
                valueAlign: cs.textAlign, whiteSpace: cs.whiteSpace, valueTopBelowLabel: vr.top >= r.bottom - 1, valueLines: Math.round(vr.height / parseFloat(cs.lineHeight || 20))}; }""")
    log(f"{key[:30]}: {info}")
page.get_by_text("Additional notes", exact=True).first.scroll_into_view_if_needed()
shot(page, "long_value", full=False)
page.set_viewport_size({"width": 390, "height": 844}); page.wait_for_timeout(500)
page.get_by_text("Additional notes", exact=True).first.scroll_into_view_if_needed()
shot(page, "long_value_phone", full=False)
