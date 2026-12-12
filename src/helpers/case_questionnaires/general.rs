//! The General Intake: ten sections asked of every new client, ending with the
//! routing questions that decide which specialized intakes are required.

use super::{
    CaseQuestionnaire, OptionHelp, QuestionnaireBlock, QuestionnaireInput::*, QuestionnaireQuestion as Q,
    RepeatGroup, ShowWhen,
};

// ── Shared option lists ──────────────────────────────────────────────────────

const YES_NO: &[&str] = &["Yes", "No"];
const YES_NO_UNSURE: &[&str] = &["Yes", "No", "Unsure"];
const YES_NO_UNSURE_DECLINED: &[&str] = &["Yes", "No", "Unsure", "Declined"];
const SAFETY_STATUS: &[&str] = &["Yes", "No", "Unsure", "Not ready", "Declined"];

/// The abuse-screen questions all share this trigger.
const SAFETY_TRIGGER: ShowWhen = ShowWhen::Any(&[
    ShowWhen::AnswerIs {
        key: "Feels safe where staying today",
        values: &["No", "Unsure"],
    },
    ShowWhen::AnswerIs {
        key: "Fear of current or former partner, family, or household member",
        values: &["Yes", "Unsure"],
    },
]);

// ── Section 1: identity, address, safe contact ───────────────────────────────

const SECTION_1: &[Q] = &[
    Q::new("First name", "First name", Text)
    .say("What is your first name?"),
    Q::new("Last name", "Last name", Text)
    .say("And your last name?"),
    Q::new("Middle name", "Middle name", Text).optional(),
    Q::new(
        "Prior, maiden, or other legal names",
        "Prior / maiden / other legal names",
        TextArea,
    )
    .optional()
    .help("One per line."),
    Q::new("Preferred name", "Preferred name", Text)
    .say("What would you like us to call you?"),
    Q::new("Date of birth", "Date of birth", Date)
    .say("What is your date of birth?"),
    Q::new(
        "Date of birth status",
        "If the date of birth is not known",
        Select(&["Provided above", "Unknown", "Declined"]),
    )
    .optional(),
    Q::new(
        "Gender",
        "Gender",
        SelectOther(&[
            "Woman",
            "Man",
            "Nonbinary",
            "Another identity",
            "Unsure",
            "Declined",
        ]),
    ),
    Q::new(
        "Pronouns",
        "Pronouns",
        SelectOther(&["She/her", "He/him", "They/them", "Other", "Declined"]),
    )
    .optional(),
    Q::new(
        "Preferred language",
        "Preferred language",
        SelectOther(&[
            "English",
            "Spanish",
            "Mandarin",
            "Cantonese",
            "Bengali",
            "Russian",
            "Haitian Creole",
            "Arabic",
            "Korean",
            "French",
            "Urdu",
            "Polish",
            "Other",
            "Declined",
        ]),
    ),
    Q::new(
        "Interpreter needed",
        "Interpreter needed",
        Select(YES_NO_UNSURE),
    )
    .say("Would you like an interpreter for our calls?"),
    Q::new(
        "Residential street address",
        "Residential street address",
        TextArea,
    )
    .help("Street, unit, city, state, ZIP — or note shelter / no fixed address.")
    .say("What is your current address?"),
    Q::new(
        "Address is confidential",
        "Address is confidential",
        Select(&["Yes", "No", "Unsure"]),
    )
    .say("Do you need us to keep your address private?"),
    Q::new("Safe mailing address", "Safe mailing address", TextArea).when(ShowWhen::AnswerIs {
        key: "Address is confidential",
        values: &["Yes", "Unsure"],
    }),
    Q::new("Phone", "Phone", Phone)
    .say("What is the best phone number to reach you?"),
    Q::new("Email", "Email", Email)
    .say("What is your email address?"),
    Q::new(
        "Safe contact methods",
        "Safe contact methods",
        MultiSelect(&["Call", "Text", "Email", "Voicemail", "Mail", "Other"]),
    )
    .say("What are safe ways for us to contact you?"),
    Q::new(
        "Unsafe contact methods",
        "Unsafe contact methods",
        MultiSelect(&[
            "Call", "Text", "Email", "Voicemail", "Mail", "None", "Other",
        ]),
    )
    .say("Are there any ways we should never contact you?"),
    Q::new(
        "Best time to contact",
        "Best time to contact",
        SelectOther(&[
            "Morning",
            "Afternoon",
            "Evening",
            "Specific window",
            "No preference",
        ]),
    )
    .optional(),
];

// ── Section 2: geography and service area ────────────────────────────────────

const SECTION_2: &[Q] = &[
    Q::new(
        "Is the client located in New York State",
        "Is the client located in New York State?",
        Select(YES_NO),
    )
    .say("Do you live in New York State?"),
    Q::new("Out-of-state county", "Out-of-state county", Text)
    .say("What state and county do you live in?").when(ShowWhen::AnswerIs {
        key: "Is the client located in New York State",
        values: &["No"],
    }),
    Q::new(
        "Out-of-state resource need",
        "Out-of-state resource need",
        MultiSelect(&[
            "DV",
            "Legal",
            "Immigration",
            "Housing",
            "Mental Health",
            "Employment",
            "Benefits",
            "Other",
        ]),
    )
    .when(ShowWhen::AnswerIs {
        key: "Is the client located in New York State",
        values: &["No"],
    }),
];

const LEGAL_MATTER_ADDED: &str = "Added because this involves a legal matter";

const LEGAL_MATTER: ShowWhen = ShowWhen::AnswerIs {
    key: "Involves a legal matter",
    values: &["Yes"],
};

const COURT_CASE_FILED: ShowWhen = ShowWhen::All(&[
    LEGAL_MATTER,
    ShowWhen::AnswerIs {
        key: "Court case filed",
        values: &["Yes"],
    },
]);

const INQUIRY: &[Q] = &[
    Q::new(
        "Inquiry topic",
        "What is the inquiry about?",
        Select(&[
            "Custody or visitation",
            "Child support",
            "Divorce or separation",
            "Protective order",
            "Housing",
            "Benefits",
            "Employment",
            "Immigration",
            "Something else",
        ]),
    )
    .optional()
    .say("What made you reach out to us today?")
    .deeper(&[
        "When did this start?",
        "Is there anything you need help with this week?",
    ]),
    Q::new(
        "Inquiry in the client's own words",
        "In the client's own words",
        Text,
    )
    .optional()
    .inline(),
    Q::new(
        "Involves a legal matter",
        "Does it involve a legal matter?",
        Select(&["Yes", "No", "Not sure"]),
    )
    .optional()
    .say("Is there a court case, court order or legal paperwork involved?")
    .help("For example a court case, an order, or papers the client was served."),
];

const COURT_CASE: &[Q] = &[
    Q::new(
        "Court case filed",
        "Has a court case been filed?",
        Select(&["Yes", "No", "Not sure"]),
    )
    .optional()
    .when(LEGAL_MATTER)
    .say("Has anyone filed a case in court about this?")
    .added_because(LEGAL_MATTER_ADDED),
    Q::new(
        "Court case filed where the client lives",
        "Where was it filed?",
        Checkbox("Same as where the client lives"),
    )
    .optional()
    .when(COURT_CASE_FILED)
    .say("Which state and county is the court case in?")
    .help("This can be different from where the client lives. It decides which court and rules apply.")
    .added_because(LEGAL_MATTER_ADDED),
    Q::new(COURT_CASE_STATE, "State", Select(US_STATES))
        .optional()
        .when(COURT_CASE_ELSEWHERE)
        .inline()
        .added_because(LEGAL_MATTER_ADDED),
    Q::new(COURT_CASE_COUNTY, "County", Text)
        .optional()
        .when(COURT_CASE_ELSEWHERE)
        .inline()
        .added_because(LEGAL_MATTER_ADDED),
];

pub const COURT_CASE_STATE: &str = "Court case state";
pub const COURT_CASE_COUNTY: &str = "Court case county";

const COURT_CASE_ELSEWHERE: ShowWhen = ShowWhen::All(&[
    COURT_CASE_FILED,
    ShowWhen::AnswerIs {
        key: "Court case filed where the client lives",
        values: &["No", ""],
    },
]);

const US_STATES: &[&str] = &[
    "Alabama", "Alaska", "Arizona", "Arkansas", "California", "Colorado", "Connecticut",
    "Delaware", "District of Columbia", "Florida", "Georgia", "Hawaii", "Idaho", "Illinois",
    "Indiana", "Iowa", "Kansas", "Kentucky", "Louisiana", "Maine", "Maryland", "Massachusetts",
    "Michigan", "Minnesota", "Mississippi", "Missouri", "Montana", "Nebraska", "Nevada",
    "New Hampshire", "New Jersey", "New Mexico", "New York", "North Carolina", "North Dakota",
    "Ohio", "Oklahoma", "Oregon", "Pennsylvania", "Puerto Rico", "Rhode Island",
    "South Carolina", "South Dakota", "Tennessee", "Texas", "Utah", "Vermont", "Virginia",
    "Washington", "West Virginia", "Wisconsin", "Wyoming",
];

// ── Section 3: referral source ───────────────────────────────────────────────

const ORGANIZATIONAL_REFERRAL: &[&str] = &[
    "NYC agency",
    "Court",
    "Legal provider",
    "CBO",
    "DV provider",
    "FJC",
    "Healthcare",
    "School or college",
    "Workforce provider",
    "Elected or government office",
    "Faith community",
];

pub const REFERRAL_SOURCE_KEY: &str = "Referral source category";

const SECTION_3: &[Q] = &[
    Q::new(
        REFERRAL_SOURCE_KEY,
        "Referral source category",
        Select(&[
            "Self",
            "Friend or family",
            "NYC agency",
            "Court",
            "Legal provider",
            "CBO",
            "DV provider",
            "FJC",
            "Healthcare",
            "School or college",
            "Workforce provider",
            "Elected or government office",
            "Faith community",
            "Social media",
            "Website or search",
            "Prior client",
            "Other",
        ]),
    )
    .say("How did you hear about us?"),
    Q::new(
        "Referring organization",
        "Referring organization",
        OrganizationLookup,
    )
    .when(ShowWhen::AnswerIs {
        key: "Referral source category",
        values: ORGANIZATIONAL_REFERRAL,
    }),
    Q::new("Referring person", "Referring person", Text).optional(),
    Q::new("Referrer contact", "Referrer contact", Text)
        .optional()
        .help("Email or phone."),
    Q::new("Referral date", "Referral date", Date),
    Q::new(
        "Written referral received",
        "Written referral received",
        Select(YES_NO),
    )
    .optional(),
    Q::new("Warm handoff", "Warm handoff", Select(YES_NO)).optional(),
    Q::new(
        "Known funding or program source",
        "Known funding / program source",
        MultiSelect(&[
            "ENDGBV",
            "DoVE",
            "HRA-DSS",
            "DYCD",
            "City Council",
            "OVW-VAWA",
            "Robin Hood",
            "Foundation",
            "General operating",
            "Unrestricted",
            "Other",
            "Unknown",
        ]),
    )
    .optional(),
];

// ── Section 4: household and children ────────────────────────────────────────

const CHILD_FIELDS: &[Q] = &[
    Q::new("full name", "Full name", Text),
    Q::new("date of birth", "Date of birth", Date),
    Q::new(
        "date of birth status",
        "Date of birth status",
        Select(&["Exact", "Approximate", "Unknown"]),
    )
    .optional(),
    Q::new(
        "gender",
        "Gender",
        SelectOther(&[
            "Girl / female",
            "Boy / male",
            "Nonbinary",
            "Another",
            "Unsure",
            "Declined",
        ]),
    ),
    Q::new(
        "lives with client",
        "Lives with client",
        SelectOther(&["Full time", "Part time", "No", "Other"]),
    ),
    Q::new("school or daycare", "School / daycare", Text)
        .optional()
        .help("Name, or N/A."),
    Q::new(
        "educational supports",
        "IEP / 504 / educational supports",
        Select(&["Yes", "No", "Unsure", "N/A"]),
    )
    .optional(),
    Q::new(
        "medical or developmental needs",
        "Medical / developmental / behavioral / sensory / access needs",
        TextArea,
    )
    .optional(),
    Q::new(
        "included in current court case",
        "Included in current court case",
        Select(YES_NO_UNSURE),
    ),
    Q::new(
        "included in supervised visitation",
        "Included in supervised visitation / safe exchange",
        Select(YES_NO_UNSURE),
    ),
];

const CHILD_REPEAT: &[RepeatGroup] = &[RepeatGroup {
    count_key: "Number of dependent children",
    noun: "Child",
    fields: CHILD_FIELDS,
    max: 12,
}];

const SECTION_4: &[Q] = &[
    Q::new("Household size", "Household size", Number)
    .say("How many people live in your home, including you?"),
    Q::new(
        "Who lives with client",
        "Who lives with client",
        MultiSelect(&[
            "Children",
            "Spouse or partner",
            "Parent",
            "Other relatives",
            "Roommate",
            "Other",
            "Lives alone",
        ]),
    ),
    Q::new(
        "Number of dependent children",
        "Number of dependent children",
        Number,
    )
    .say("How many children depend on you?"),
];

// ── Section 5: demographics, accessibility, identity ─────────────────────────

const SECTION_5: &[Q] = &[
    Q::new(
        "Race",
        "Race",
        MultiSelect(&[
            "American Indian or Alaska Native",
            "Asian",
            "Black or African American",
            "Native Hawaiian or Other Pacific Islander",
            "White",
            "Middle Eastern or North African",
            "Other",
            "Declined",
        ]),
    ),
    Q::new(
        "Hispanic or Latino origin",
        "Hispanic / Latino origin",
        Select(&["Yes", "No", "Another description", "Declined"]),
    ),
    Q::new(
        "LGBTQIA+ identity",
        "LGBTQIA+ identity",
        Select(YES_NO_UNSURE_DECLINED),
    )
    .optional(),
    Q::new(
        "Disability or access condition",
        "Disability / access condition",
        Select(YES_NO_UNSURE_DECLINED),
    ),
    Q::new(
        "Accommodation requested",
        "Accommodation requested",
        MultiSelect(&[
            "Extra time",
            "Questions read aloud",
            "Written instructions",
            "Interpreter",
            "Breaks",
            "Remote access",
            "Mobility access",
            "Other",
        ]),
    )
    .when(ShowWhen::AnswerIs {
        key: "Disability or access condition",
        values: &["Yes"],
    }),
    Q::new("Country of origin", "Country of origin", Text)
    .say("What country were you born in?"),
    Q::new(
        "Immigrant identity",
        "Immigrant identity",
        Select(&["Yes", "No", "Unsure", "Prefer not to answer"]),
    ),
    Q::new(
        "Current immigration status",
        "Current immigration status (client-reported)",
        SelectOther(&[
            "US citizen",
            "LPR",
            "Visa status",
            "Refugee or asylee",
            "TPS",
            "DACA",
            "Pending",
            "Overstay / no current status",
            "Other",
            "Unsure",
            "Declined",
        ]),
    )
    .when(ShowWhen::AnswerIs {
        key: "Immigrant identity",
        values: &["Yes", "Unsure"],
    }),
    Q::new(
        "Veteran status",
        "Veteran status",
        Select(&["Yes", "No", "Declined"]),
    )
    .say("Have you served in the military?"),
];

// ── Section 6: income, employment, benefits ──────────────────────────────────

const INCOME_SOURCES: &[&str] = &[
    "Wages or salary",
    "Self-employment",
    "Gig",
    "Tips",
    "Overtime",
    "Commission",
    "Pension or retirement",
    "Child support",
    "Maintenance",
    "SSI",
    "SSDI",
    "Social Security",
    "Cash Assistance / TANF",
    "Unemployment",
    "Workers comp",
    "Family support",
    "Rental or investment",
    "None",
    "Other",
];

const BENEFITS: &[&str] = &[
    "SNAP",
    "Cash Assistance",
    "Medicaid",
    "Medicare",
    "SSI",
    "SSDI",
    "WIC",
    "Childcare subsidy",
    "Section 8 / HCV",
    "NYCHA",
    "FHEPS",
    "CityFHEPS",
    "Unemployment",
    "HEAP",
    "Other",
    "None",
    "Declined",
];

/// Income detail repeats per reported source; the count question keeps the
/// entry count explicit rather than inferring it from the multi-select.
const INCOME_REPEAT: &[RepeatGroup] = &[
    RepeatGroup {
        count_key: "Number of income sources to detail",
        noun: "Income source",
        fields: &[
            Q::new("name", "Source", Text),
            Q::new("amount", "Gross amount", Currency),
            Q::new(
                "frequency",
                "Frequency",
                Select(&[
                    "Weekly",
                    "Biweekly",
                    "Semimonthly",
                    "Monthly",
                    "Annual",
                    "Variable",
                ]),
            ),
        ],
        max: 8,
    },
    RepeatGroup {
        count_key: "Number of benefits to detail",
        noun: "Benefit",
        fields: &[
            Q::new("name", "Benefit", Text),
            Q::new(
                "status",
                "Status",
                Select(&[
                    "Active",
                    "Pending",
                    "Recertification due",
                    "Denied",
                    "Appealing",
                    "Interrupted",
                    "Unsure",
                ]),
            ),
        ],
        max: 10,
    },
    RepeatGroup {
        count_key: "Number of other household earners",
        noun: "Household earner",
        fields: &[
            Q::new("member", "Household member", Text),
            Q::new("source", "Income source", Text),
            Q::new("amount", "Gross amount", Currency).optional(),
            Q::new(
                "frequency",
                "Frequency",
                Select(&[
                    "Weekly",
                    "Biweekly",
                    "Semimonthly",
                    "Monthly",
                    "Annual",
                    "Variable",
                    "Unknown",
                ]),
            )
            .optional(),
        ],
        max: 8,
    },
];

const SECTION_6: &[Q] = &[
    Q::new(
        "Current employment status",
        "Current employment status",
        SelectOther(&[
            "Employed full time",
            "Employed part time",
            "Self-employed",
            "Gig or contract",
            "Unemployed seeking",
            "Unemployed not seeking",
            "Student or training",
            "On leave",
            "Retired",
            "Unable to work",
            "Other",
        ]),
    )
    .say("Are you working right now?"),
    Q::new("Income sources", "Income source(s)", MultiSelect(INCOME_SOURCES)),
    Q::new(
        "Number of income sources to detail",
        "How many income sources need amounts recorded?",
        Number,
    )
    .optional()
    .help("Leave blank or zero if the only answer above was None."),
    Q::new(
        "Income verification status",
        "Income verification status",
        Select(&[
            "Client reported",
            "Document verified",
            "Partially verified",
            "Unknown",
        ]),
    )
    .optional(),
    Q::new(
        "Benefits currently received",
        "Benefits currently received",
        MultiSelect(BENEFITS),
    )
    .say("Are you getting any benefits right now, like SNAP or Medicaid?"),
    Q::new(
        "Number of benefits to detail",
        "How many benefits need a status recorded?",
        Number,
    )
    .optional(),
    Q::new(
        "Help with benefits requested",
        "Help with benefits requested",
        Select(YES_NO_UNSURE),
    ),
    Q::new(
        "Number of other household earners",
        "How many other household members have cash income?",
        Number,
    )
    .optional()
    .when(ShowWhen::CountAbove {
        key: "Household size",
        than: 1,
    }),
];

// ── Section 7: housing and basic stability ───────────────────────────────────

const SECTION_7: &[Q] = &[
    Q::new(
        "Current housing situation",
        "Current housing situation",
        SelectOther(&[
            "Own or rent, stable",
            "With family or friends",
            "Shelter",
            "Transitional or supportive",
            "Hotel or motel",
            "At risk of eviction",
            "Unsheltered",
            "Other",
            "Declined",
        ]),
    )
    .say("Where are you living right now?"),
    Q::new(
        "Can safely remain for 30 days",
        "Can the client safely remain there for the next 30 days?",
        Select(YES_NO_UNSURE),
    )
    .say("Can you safely stay there for the next 30 days?"),
    Q::new(
        "Eviction or utility papers",
        "Eviction / housing court / utility papers",
        Select(YES_NO_UNSURE),
    ),
    Q::new(
        "Enough food for several days",
        "Enough food for the household for the next several days",
        Select(YES_NO_UNSURE),
    )
    .say("Do you have enough food for the next few days?"),
    Q::new(
        "Enough income for monthly expenses",
        "Enough income for basic monthly expenses",
        Select(YES_NO_UNSURE),
    ),
];

// ── Section 8: systems, barriers, biopsychosocial screen ─────────────────────

const SECTION_8: &[Q] = &[
    Q::new(
        "Systems currently involved",
        "Systems currently involved",
        MultiSelect(&[
            "Family Court",
            "Supreme Court",
            "Housing Court",
            "Criminal Court",
            "ACS-CPS",
            "USCIS",
            "Immigration Court",
            "HRA-DSS",
            "SSA",
            "Medicaid",
            "DOE",
            "Shelter or housing",
            "Healthcare",
            "Child Support",
            "Workforce",
            "Probation or parole",
            "Other",
            "None",
        ]),
    ),
    Q::new(
        "Ability to manage paperwork",
        "Ability to manage paperwork / appointments / deadlines",
        Select(&[
            "Easy",
            "Somewhat difficult",
            "Very difficult",
            "Need significant help",
            "Unsure",
        ]),
    ),
    Q::new(
        "Reliable childcare",
        "Reliable childcare",
        Select(&["Yes", "No", "Sometimes", "Unsure", "N/A"]),
    ),
    Q::new(
        "Reliable transportation",
        "Reliable transportation",
        Select(&["Yes", "No", "Sometimes", "Unsure"]),
    ),
    Q::new(
        "Digital access level",
        "Digital access and skills",
        Select(&[
            "Independent",
            "Some help",
            "Significant help",
            "No access",
        ]),
    ),
    Q::new(
        "Digital tasks needing help",
        "Digital tasks needing help",
        MultiSelect(&[
            "Email",
            "Upload files",
            "Video",
            "Online forms",
            "Other",
        ]),
    )
    .optional(),
    Q::new(
        "Schedule barrier",
        "Work / school / caregiving schedule barrier",
        MultiSelect(&[
            "Work",
            "School",
            "Caregiving",
            "Court",
            "Medical",
            "None",
            "Other",
        ]),
    ),
    Q::new(
        "How manageable things feel",
        "How manageable does everything feel right now?",
        Select(&[
            "Mostly manageable",
            "Difficult but manageable",
            "Very difficult",
            "Overwhelmed",
            "Unsure",
        ]),
    ),
    Q::new(
        "Trusted support person available",
        "Trusted support person available",
        Select(&["Yes", "Sometimes", "No", "Unsure", "Declined"]),
    )
    .optional(),
    Q::new(
        "What is going well",
        "What is going well / stable",
        TextArea,
    )
    .optional(),
    Q::new("Top client priority", "Top client priority", TextArea)
        .help("In the client's own words.")
        .say("What matters most to you right now?"),
    Q::new("Priority 2", "Priority 2", Text).optional(),
    Q::new("Priority 3", "Priority 3", Text).optional(),
];

// ── Section 9: domestic violence and safety screen ───────────────────────────

const SECTION_9: &[Q] = &[
    Q::new(
        "Feels safe where staying today",
        "Feels safe where staying today",
        Select(SAFETY_STATUS),
    )
    .say("Do you feel safe where you are staying today?"),
    Q::new(
        "Fear of current or former partner, family, or household member",
        "Fear of current / former partner, family, or household member",
        Select(SAFETY_STATUS),
    )
    .say("Are you afraid of a current or former partner, a family member, or someone you live with?"),
    Q::new("Physical abuse", "Physical abuse", Select(SAFETY_STATUS)).when(SAFETY_TRIGGER),
    Q::new(
        "Strangulation or suffocation",
        "Strangulation / suffocation",
        Select(SAFETY_STATUS),
    )
    .when(SAFETY_TRIGGER),
    Q::new(
        "Sexual violence or coercion",
        "Sexual violence / coercion",
        Select(SAFETY_STATUS),
    )
    .when(SAFETY_TRIGGER),
    Q::new(
        "Psychological or emotional abuse",
        "Psychological / emotional abuse",
        Select(SAFETY_STATUS),
    )
    .when(SAFETY_TRIGGER),
    Q::new(
        "Financial or economic abuse",
        "Financial / economic abuse",
        Select(SAFETY_STATUS),
    )
    .when(SAFETY_TRIGGER),
    Q::new(
        "Coercive control or isolation",
        "Coercive control / isolation",
        Select(SAFETY_STATUS),
    )
    .when(SAFETY_TRIGGER),
    Q::new(
        "Stalking or monitoring",
        "Stalking / monitoring",
        Select(SAFETY_STATUS),
    )
    .when(SAFETY_TRIGGER),
    Q::new(
        "Technology-facilitated abuse",
        "Technology-facilitated abuse",
        Select(SAFETY_STATUS),
    )
    .when(SAFETY_TRIGGER),
    Q::new(
        "Threats or intimidation",
        "Threats / intimidation / threats to kill",
        Select(SAFETY_STATUS),
    )
    .when(SAFETY_TRIGGER),
    Q::new(
        "Immigration-related abuse",
        "Immigration-related abuse / threats involving ICE or immigration authorities",
        Select(SAFETY_STATUS),
    )
    .when(SAFETY_TRIGGER),
    Q::new(
        "Court or litigation abuse",
        "Court / custody / litigation abuse",
        Select(SAFETY_STATUS),
    )
    .when(SAFETY_TRIGGER),
    Q::new(
        "Work, school, or housing interference",
        "Work / school / housing interference",
        MultiSelect(&[
            "Work",
            "School",
            "Housing",
            "Appointments",
            "None",
            "Other",
        ]),
    )
    .when(SAFETY_TRIGGER),
    Q::new(
        "Most recent incident",
        "Most recent incident",
        Select(&[
            "Within 24 hours",
            "Within 7 days",
            "Within 30 days",
            "Within 3 months",
            "Within 1 year",
            "More than 1 year",
            "Ongoing",
            "Unsure",
            "Not ready",
        ]),
    )
    .when(SAFETY_TRIGGER),
    Q::new(
        "Weapons or threatened weapon",
        "Weapons / threatened weapon",
        Select(&["Yes", "No", "Unsure", "Not ready"]),
    )
    .when(SAFETY_TRIGGER),
    Q::new(
        "Order of Protection",
        "Order of Protection",
        Select(&["Current", "Past", "Never", "Unsure"]),
    )
    .when(SAFETY_TRIGGER),
    Q::new(
        "Safety planning requested",
        "Safety planning requested",
        Select(&["Yes", "No", "Unsure", "Not now"]),
    )
    .when(SAFETY_TRIGGER),
    Q::new(
        "Relationship of person causing harm",
        "Relationship of person causing harm to client",
        SelectOther(&[
            "Current spouse",
            "Former spouse",
            "Current intimate partner",
            "Former intimate partner",
            "Dating partner",
            "Co-parent",
            "Family member",
            "Household member",
            "Other",
            "Unsure",
            "Not ready",
            "Declined",
        ]),
    )
    .when(SAFETY_TRIGGER),
    Q::new(
        "Children affected",
        "Children present, exposed, threatened, or otherwise affected",
        Select(SAFETY_STATUS),
    )
    .when(SAFETY_TRIGGER),
];

// ── Section 10: specialized intake routing ───────────────────────────────────

pub const SUPPORT_NEEDED_KEY: &str = "Support needed";
pub const SUPERVISED_VISITATION: &str = "Supervised visitation";
pub const NOT_SURE_YET: &str = "I'm not sure yet. I'd like to talk it through.";

const SUPPORT_OPTIONS: &[OptionHelp] = &[
    OptionHelp {
        option: "Legal",
        description: "Help with a court case, order or legal paperwork",
        note: None,
    },
    OptionHelp {
        option: "Social services",
        description: "Help with benefits, housing or other basic needs",
        note: None,
    },
    OptionHelp {
        option: "Community referrals",
        description: "Connecting you with other local programs",
        note: None,
    },
    OptionHelp {
        option: "Mental health support",
        description: "Counseling or someone to talk to",
        note: None,
    },
    OptionHelp {
        option: "Post-judgment enforcement",
        description: "Getting an existing court order followed",
        note: None,
    },
    OptionHelp {
        option: "Victim assistance",
        description: "Support after harm or a crime",
        note: None,
    },
    OptionHelp {
        option: "Recovery services",
        description: "Support with substance use recovery",
        note: None,
    },
    OptionHelp {
        option: "Career development",
        description: "Job search, training or resume help",
        note: None,
    },
    OptionHelp {
        option: "Immigration",
        description: "Questions about immigration status or papers",
        note: None,
    },
    OptionHelp {
        option: SUPERVISED_VISITATION,
        description: "Safe, supervised visits between a parent and child",
        note: Some(
            "Supervised visitation can't be combined with other services. If you choose it, our team will talk with you about which fits best.",
        ),
    },
];

const LEGACY_ROUTING_KEYS: &[&str] = &[
    "Family or matrimonial legal help needed",
    "Immigration help needed",
    "Mental health support wanted",
    "Employment help wanted",
    "Supervised visitation needed",
    "Resource or stabilization help needed",
];
const LEGACY_ROUTING: ShowWhen = ShowWhen::AnyAnswered(LEGACY_ROUTING_KEYS);

const SECTION_10: &[Q] = &[
    Q::new(
        SUPPORT_NEEDED_KEY,
        "What support does the client need?",
        MultiSelect(&[
            "Legal",
            "Social services",
            "Community referrals",
            "Mental health support",
            "Post-judgment enforcement",
            "Victim assistance",
            "Recovery services",
            "Career development",
            "Immigration",
            SUPERVISED_VISITATION,
            NOT_SURE_YET,
        ]),
    )
    .when(ShowWhen::NoneAnswered(LEGACY_ROUTING_KEYS))
    .say("What kind of support are you looking for? You can pick more than one.")
    .help("Check all that apply. The client can pick more than one; the triage reviewer will talk with them about what fits.")
    .option_help(SUPPORT_OPTIONS),
    Q::new(
        "Family or matrimonial legal help needed",
        "Family / matrimonial legal help needed",
        Select(YES_NO_UNSURE),
    )
    .say("Do you need help with a family, custody or divorce legal matter?")
    .when(LEGACY_ROUTING),
    Q::new(
        "Immigration help needed",
        "Immigration help needed",
        Select(YES_NO_UNSURE_DECLINED),
    )
    .say("Do you need help with an immigration matter?")
    .when(LEGACY_ROUTING),
    Q::new(
        "Mental health support wanted",
        "Mental health / counseling support wanted, or functioning affected",
        Select(&["Yes", "No", "Unsure", "Maybe later", "Declined"]),
    )
    .say("Would it help to talk with a counselor about how you are doing?")
    .when(LEGACY_ROUTING),
    Q::new(
        "Employment help wanted",
        "Employment / career / training help wanted",
        Select(YES_NO_UNSURE),
    )
    .say("Would you like help finding work or training?")
    .when(LEGACY_ROUTING),
    Q::new(
        "Supervised visitation needed",
        "Supervised visitation / monitored or safe exchange ordered, requested, or being considered",
        Select(YES_NO_UNSURE),
    )
    .say("Is supervised visitation or a safe exchange of the children part of this?")
    .when(LEGACY_ROUTING),
    Q::new(
        "Resource or stabilization help needed",
        "Resource / stabilization help needed",
        MultiSelect(&[
            "Housing",
            "Food",
            "Benefits",
            "Childcare",
            "Transportation",
            "Healthcare",
            "Technology",
            "Documents",
            "Other",
            "None",
        ]),
    )
    .say("Do you need help with housing, food, benefits or anything else right now?")
    .when(LEGACY_ROUTING),
];

pub const GUIDED_STEPS: &[&str] = &[
    "About you",
    "Inquiry and location",
    "Support needs",
    "Household and safety",
    "Income and benefits",
    "Review and send",
];

pub const GUIDED_REVIEW_MINUTES: u8 = 5;

pub const GENERAL_QUESTIONNAIRE: CaseQuestionnaire = CaseQuestionnaire {
    slug: "general-intake",
    title: "General intake",
    description: "Asked of every new client. The final section decides which specialized intakes are required.",
    section: "Questionnaire: General intake",
    blocks: &[
        QuestionnaireBlock::new(
            "Client identity, address, and safe contact",
            "Every new client.",
            SECTION_1,
        )
        .step(1, 4),
        QuestionnaireBlock::new(
            "Demographics, accessibility, and identity",
            "Used for accommodation and for funder reporting.",
            SECTION_5,
        )
        .step(1, 1),
        QuestionnaireBlock::new(
            "Inquiry and legal matter",
            "What the client is reaching out about.",
            INQUIRY,
        )
        .step(2, 4),
        QuestionnaireBlock::new("Referral source", "How the client reached us.", SECTION_3)
            .step(2, 2),
        QuestionnaireBlock::new(
            "Geography and service area",
            "Determines whether the client is inside the service area.",
            SECTION_2,
        )
        .step(2, 2),
        QuestionnaireBlock::new(
            "Court case",
            "Where a filed court case is, when there is one.",
            COURT_CASE,
        )
        .step(2, 2),
        QuestionnaireBlock::new(
            "Specialized intake routing",
            "These answers decide which specialized intakes are required.",
            SECTION_10,
        )
        .step(3, 2),
        QuestionnaireBlock::new(
            "Systems, barriers, and biopsychosocial screen",
            "What the client is already navigating, and what makes it harder.",
            SECTION_8,
        )
        .step(3, 3),
        QuestionnaireBlock::new(
            "Household and children",
            "Child details appear once dependent children are reported.",
            SECTION_4,
        )
        .repeating(CHILD_REPEAT)
        .step(4, 3),
        QuestionnaireBlock::new(
            "Housing and basic stability",
            "Immediate stability screen.",
            SECTION_7,
        )
        .step(4, 2),
        QuestionnaireBlock::new(
            "Domestic violence and safety screen",
            "The first two questions are asked of everyone; the rest appear if either indicates a concern.",
            SECTION_9,
        )
        .step(4, 5),
        QuestionnaireBlock::new(
            "Income, employment, and benefits",
            "Amounts and statuses are recorded per source below.",
            SECTION_6,
        )
        .repeating(INCOME_REPEAT)
        .step(5, 10),
    ],
};
