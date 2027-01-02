use std::{
    collections::{BTreeMap, BTreeSet},
    ops::Range,
};

use pulldown_cmark::{Event, HeadingLevel, Options, Parser, Tag, TagEnd};

use crate::hexagon::domain::document::{Document, Kind, Status};

/// Returns every body problem, empty when valid. Rejected records need only a sound structure;
/// others must also be complete.
pub fn validate_document(document: &Document) -> Vec<String> {
    validate(document, document.metadata().status() != Status::Rejected)
}

/// Returns structural problems only, so a proposal may still have unfinished content.
pub fn validate_document_structure(document: &Document) -> Vec<String> {
    validate(document, false)
}

fn validate(document: &Document, complete: bool) -> Vec<String> {
    let kind = document.metadata().id().kind();
    let headings = collect_headings(document.body());
    let mut errors = Vec::new();
    let expected_title = format!(
        "{}: {}",
        document.metadata().id(),
        document.metadata().title()
    );

    if !headings
        .first()
        .is_some_and(|heading| heading.level == HeadingLevel::H1 && heading.title == expected_title)
    {
        errors.push("first heading must match `# <ID>: <Title>` metadata".into());
    }

    if headings
        .iter()
        .skip(1)
        .any(|heading| heading.level == HeadingLevel::H1)
    {
        errors.push("document must contain only one level-one title heading".into());
    }

    if headings
        .iter()
        .any(|heading| heading.level == HeadingLevel::H2 && heading.title == "Status")
    {
        errors.push(
            "status belongs only in YAML front matter; remove the `## Status` heading".into(),
        );
    }

    let sections: &[&str] = match kind {
        Kind::Decision => &["Context", "Decision", "Consequences", "References"],
        Kind::Specification => &[
            "Context",
            "Requirements and constraints",
            "Options",
            "Design",
            "Adoption",
            "Open questions",
            "References",
        ],
    };
    let required = match kind {
        Kind::Specification if complete => &sections[..5],
        _ => &sections[..3],
    };
    let level_two: Vec<&str> = headings
        .iter()
        .filter_map(|heading| (heading.level == HeadingLevel::H2).then_some(heading.title.as_str()))
        .collect();

    for section in sections {
        let count = level_two
            .iter()
            .filter(|heading| **heading == *section)
            .count();

        if count == 0 && required.contains(section) {
            errors.push(format!("missing required `## {section}` section"));
        } else if count > 1 {
            errors.push(format!("duplicate `## {section}` sections"));
        } else if count == 1
            && section_text(document.body(), &headings, section)
                .trim()
                .is_empty()
        {
            errors.push(format!("`## {section}` must contain content"));
        }
    }

    let section_order: Vec<usize> = sections
        .iter()
        .filter_map(|name| level_two.iter().position(|heading| heading == name))
        .collect();

    if section_order.windows(2).any(|pair| pair[0] >= pair[1]) {
        errors.push("sections are not in template order".into());
    }

    if kind == Kind::Specification {
        errors.extend(validate_specification_tables(
            document.body(),
            &headings,
            complete,
        ));
    }

    if complete {
        for (line_number, line) in document.body().lines().enumerate() {
            let trimmed = line.trim();

            if trimmed.contains("Replace with") || trimmed.starts_with("[TODO") {
                errors.push(format!(
                    "unresolved template placeholder on body line {}",
                    line_number + 1
                ));
            }
        }
    }

    errors
}

enum Criterion {
    Requirement(String),
    Constraint,
}

fn validate_specification_tables(
    markdown: &str,
    headings: &[Heading],
    complete: bool,
) -> Vec<String> {
    let criteria_text = section_text(markdown, headings, "Requirements and constraints");
    let criteria_headings = collect_headings(criteria_text);
    let mut errors = Vec::new();

    for section in ["Requirements", "Constraints"] {
        let count = criteria_headings
            .iter()
            .filter(|heading| heading.level == HeadingLevel::H3 && heading.title == section)
            .count();

        if count == 0 && section == "Requirements" {
            errors.push("missing required `### Requirements` subsection".into());
        } else if count > 1 {
            errors.push(format!("duplicate `### {section}` subsections"));
        }
    }

    let requirements = collect_tables(section_text(
        criteria_text,
        &criteria_headings,
        "Requirements",
    ));
    let requirement_rows = table_rows(
        &requirements,
        &["id", "priority", "requirement"],
        "Requirements",
        &mut errors,
    );
    let mut criteria = validate_requirements(requirement_rows, &mut errors);

    if criteria_headings
        .iter()
        .any(|heading| heading.level == HeadingLevel::H3 && heading.title == "Constraints")
    {
        let constraints = collect_tables(section_text(
            criteria_text,
            &criteria_headings,
            "Constraints",
        ));
        let constraint_rows = table_rows(
            &constraints,
            &["id", "constraint"],
            "Constraints",
            &mut errors,
        );

        validate_constraints(constraint_rows, &mut criteria, &mut errors);
    }

    if !criteria.keys().any(|id| id.starts_with("FR-")) {
        errors.push("specification comparison requires at least one functional requirement".into());
    }

    let options_text = section_text(markdown, headings, "Options");

    validate_options(options_text, &criteria, complete, &mut errors);

    errors
}

fn validate_requirements(
    rows: &[Vec<String>],
    errors: &mut Vec<String>,
) -> BTreeMap<String, Criterion> {
    let mut criteria = BTreeMap::new();

    for row in rows {
        if row.len() != 3 {
            errors.push("requirement table row must have three cells".into());
            continue;
        }

        let id = row[0].trim().to_ascii_uppercase();
        let id_number = id.strip_prefix("NFR-").or_else(|| id.strip_prefix("FR-"));

        if !id_number.is_some_and(|number| {
            number.len() >= 3 && number.bytes().all(|byte| byte.is_ascii_digit())
        }) {
            errors.push(format!("invalid requirement ID `{}`", row[0]));
            continue;
        }

        let priority = row[1].trim().to_ascii_uppercase();

        if !matches!(priority.as_str(), "MUST" | "SHOULD" | "MAY") {
            errors.push(format!(
                "criterion `{id}` has invalid priority `{}`",
                row[1]
            ));
        }

        if row[2].trim().is_empty() {
            errors.push(format!("criterion `{id}` needs a description"));
        }

        if criteria
            .insert(id.clone(), Criterion::Requirement(priority))
            .is_some()
        {
            errors.push(format!("duplicate criterion ID `{id}`"));
        }
    }

    criteria
}

fn validate_constraints(
    rows: &[Vec<String>],
    criteria: &mut BTreeMap<String, Criterion>,
    errors: &mut Vec<String>,
) {
    for row in rows {
        if row.len() != 2 {
            errors.push("constraint table row must have two cells".into());
            continue;
        }

        let id = row[0].trim().to_ascii_uppercase();
        let id_number = id.strip_prefix("C-");

        if !id_number.is_some_and(|number| {
            number.len() >= 3 && number.bytes().all(|byte| byte.is_ascii_digit())
        }) {
            errors.push(format!("invalid constraint ID `{}`", row[0]));
            continue;
        }

        if row[1].trim().is_empty() {
            errors.push(format!("constraint `{id}` needs a description"));
        }

        if criteria.insert(id.clone(), Criterion::Constraint).is_some() {
            errors.push(format!("duplicate criterion ID `{id}`"));
        }
    }
}

fn table_rows<'a>(
    tables: &'a [Table],
    required_headers: &[&str],
    section: &str,
    errors: &mut Vec<String>,
) -> &'a [Vec<String>] {
    if tables.len() > 1 {
        errors.push(format!(
            "`### {section}` must contain exactly one canonical table"
        ));
    }

    let Some(table) = tables.first() else {
        errors.push(format!("`### {section}` is missing its table"));

        return &[];
    };
    let Some(headers) = table.first() else {
        errors.push(format!("`### {section}` table is empty"));

        return &[];
    };

    let normalized: Vec<String> = headers
        .iter()
        .map(|header| header.trim().to_ascii_lowercase())
        .collect();

    for required in required_headers {
        if !normalized.iter().any(|header| header == required) {
            errors.push(format!(
                "`### {section}` table is missing `{required}` column"
            ));
        }
    }

    if normalized.len() != required_headers.len()
        || !normalized
            .iter()
            .map(String::as_str)
            .eq(required_headers.iter().copied())
    {
        errors.push(format!(
            "`### {section}` table columns are not in canonical order"
        ));
    }

    &table[1..]
}

/// What every comparison table of one specification is checked against.
struct Comparison<'a> {
    criteria: &'a BTreeMap<String, Criterion>,
    complete: bool,
}

fn validate_options(
    options_text: &str,
    criteria: &BTreeMap<String, Criterion>,
    complete: bool,
    errors: &mut Vec<String>,
) {
    let comparison = Comparison { criteria, complete };
    let themes: Vec<Heading> = collect_headings(options_text)
        .into_iter()
        .filter(|heading| heading.level == HeadingLevel::H3)
        .collect();
    let mut seen_criteria = BTreeSet::new();

    if themes.is_empty() {
        seen_criteria.extend(comparison.validate(
            &collect_tables(options_text),
            options_text,
            errors,
        ));
    } else {
        let preamble = &options_text[..themes[0].range.start];

        if !collect_tables(preamble).is_empty()
            || preamble
                .lines()
                .any(|line| line.trim().starts_with("**Chosen option:**"))
        {
            errors.push(
                "`## Options` comparisons and choices must be inside a named theme when using themes"
                    .into(),
            );
        }

        let mut names = BTreeSet::new();

        for (index, theme) in themes.iter().enumerate() {
            if theme.title.trim().is_empty()
                || !names.insert(theme.title.trim().to_ascii_lowercase())
            {
                errors.push("option themes must have unique, non-empty names".into());
            }

            let end = themes
                .get(index + 1)
                .map_or(options_text.len(), |heading| heading.range.start);
            let text = &options_text[theme.range.end..end];
            let mut theme_errors = Vec::new();

            seen_criteria.extend(comparison.validate(
                &collect_tables(text),
                text,
                &mut theme_errors,
            ));
            errors.extend(
                theme_errors
                    .into_iter()
                    .map(|error| format!("option theme `{}`: {error}", theme.title)),
            );
        }
    }

    for criterion in criteria.keys() {
        if complete && !seen_criteria.contains(criterion) {
            errors.push(format!("comparison has no row for `{criterion}`"));
        }
    }
}

impl Comparison<'_> {
    /// Checks one comparison table and returns the criteria it assesses.
    fn validate(
        &self,
        tables: &[Table],
        options_text: &str,
        errors: &mut Vec<String>,
    ) -> BTreeSet<String> {
        let mut seen_criteria = BTreeSet::new();

        if tables.len() > 1 {
            errors.push("`## Options` must contain exactly one canonical table".into());
        }

        let Some(table) = tables.first() else {
            errors.push("`## Options` is missing its comparison table".into());

            return seen_criteria;
        };
        let Some(headers) = table.first() else {
            errors.push("`## Options` table is empty".into());

            return seen_criteria;
        };

        let options = option_names(headers, errors);
        let chosen = self.chosen_option(options_text, &options, errors);

        for row in table.iter().skip(1) {
            if row.len() != headers.len() {
                errors.push("comparison row must have one cell for every option".into());
                continue;
            }

            let criterion = row[0].trim().to_ascii_uppercase();
            let Some(kind) = self.criteria.get(&criterion) else {
                errors.push(format!(
                    "comparison references unknown criterion `{criterion}`"
                ));
                continue;
            };

            if !seen_criteria.insert(criterion.clone()) {
                errors.push(format!("comparison repeats criterion `{criterion}`"));
            }

            for (option, assessment) in options.iter().zip(row.iter().skip(1)) {
                if !self.complete && assessment.trim().is_empty() {
                    continue;
                }

                let is_chosen = option.eq_ignore_ascii_case(chosen);

                self.validate_assessment(
                    (&criterion, kind),
                    (option, is_chosen),
                    assessment,
                    errors,
                );
            }
        }

        if self.complete && seen_criteria.is_empty() {
            errors.push("comparison table must assess at least one criterion".into());
        }

        seen_criteria
    }

    fn chosen_option<'a>(
        &self,
        options_text: &'a str,
        options: &[String],
        errors: &mut Vec<String>,
    ) -> &'a str {
        let choices: Vec<&str> = options_text
            .lines()
            .filter_map(|line| line.trim().strip_prefix("**Chosen option:**"))
            .map(str::trim)
            .collect();
        let chosen = choices.first().copied().unwrap_or_default();

        if choices.len() > 1 {
            errors.push("`## Options` must name at most one chosen option".into());
        }

        let is_listed = options
            .iter()
            .any(|option| option.eq_ignore_ascii_case(chosen));

        if (self.complete && chosen.is_empty()) || (!chosen.is_empty() && !is_listed) {
            errors.push("`## Options` must name a chosen option that appears in the table".into());
        }

        chosen
    }

    fn validate_assessment(
        &self,
        (criterion, kind): (&str, &Criterion),
        (option, is_chosen): (&str, bool),
        assessment: &str,
        errors: &mut Vec<String>,
    ) {
        let Some((label, explanation)) = assessment.split_once(" - ") else {
            errors.push(format!(
                "comparison cell for `{criterion}` and `{option}` needs a label and explanation separated by ` - `"
            ));

            return;
        };

        if explanation.trim().is_empty() {
            errors.push(format!(
                "comparison cell for `{criterion}` and `{option}` needs an explanation"
            ));
        }

        let label = label.trim().to_ascii_lowercase();
        let must_hold = self.complete && is_chosen;

        match kind {
            Criterion::Requirement(priority) => {
                if !matches!(
                    label.as_str(),
                    "does not meet" | "partially meets" | "fully meets"
                ) {
                    errors.push(format!(
                        "invalid requirement label `{label}` for `{criterion}`"
                    ));
                }

                if must_hold && priority == "MUST" && label != "fully meets" {
                    errors.push("chosen option does not fully meet a MUST requirement".into());
                }
            }
            Criterion::Constraint => {
                if !matches!(label.as_str(), "pass" | "fail") {
                    errors.push(format!(
                        "constraint `{criterion}` assessment must be PASS or FAIL"
                    ));
                }

                if must_hold && label == "fail" {
                    errors.push("chosen option fails a constraint".into());
                }
            }
        }
    }
}

fn option_names(headers: &[String], errors: &mut Vec<String>) -> Vec<String> {
    if headers.len() < 3 || !headers[0].trim().eq_ignore_ascii_case("criterion id") {
        errors.push(
            "comparison table must start with `Criterion ID` followed by at least two option columns".into(),
        );
    }

    let options: Vec<String> = headers
        .iter()
        .skip(1)
        .map(|name| name.trim().to_string())
        .collect();
    let mut unique_options = BTreeSet::new();

    for option in &options {
        if option.is_empty() || !unique_options.insert(option.to_ascii_lowercase()) {
            errors.push("comparison option columns must have unique, non-empty names".into());
        }
    }

    options
}

type Table = Vec<Vec<String>>;

struct Heading {
    level: HeadingLevel,
    title: String,
    range: Range<usize>,
}

fn collect_headings(markdown: &str) -> Vec<Heading> {
    let mut headings = Vec::new();
    let mut current: Option<Heading> = None;

    for (event, range) in Parser::new_ext(markdown, Options::ENABLE_TABLES).into_offset_iter() {
        match event {
            Event::Start(Tag::Heading { level, .. }) => {
                current = Some(Heading {
                    level,
                    title: String::new(),
                    range,
                });
            }
            Event::Text(text) | Event::Code(text) => {
                if let Some(heading) = current.as_mut() {
                    heading.title.push_str(&text);
                }
            }
            Event::End(TagEnd::Heading(_)) => {
                if let Some(mut heading) = current.take() {
                    heading.range.end = range.end;
                    headings.push(heading);
                }
            }
            _ => {}
        }
    }

    headings
}

fn section_text<'a>(markdown: &'a str, headings: &[Heading], section: &str) -> &'a str {
    let Some(index) = headings.iter().position(|heading| heading.title == section) else {
        return "";
    };
    let selected = &headings[index];
    let end = headings[index + 1..]
        .iter()
        .find(|heading| heading.level <= selected.level)
        .map_or(markdown.len(), |heading| heading.range.start);

    &markdown[selected.range.end..end]
}

fn collect_tables(markdown: &str) -> Vec<Table> {
    let parser = Parser::new_ext(markdown, Options::ENABLE_TABLES);
    let mut tables = Vec::new();
    let mut table = Vec::new();
    let mut row = Vec::new();
    let mut cell: Option<String> = None;

    for event in parser {
        match event {
            Event::Start(Tag::TableCell) => cell = Some(String::new()),
            Event::Text(text) | Event::Code(text) => {
                if let Some(cell) = cell.as_mut() {
                    cell.push_str(&text);
                }
            }
            Event::End(TagEnd::TableCell) => {
                if let Some(cell) = cell.take() {
                    row.push(cell.trim().to_string());
                }
            }
            Event::End(TagEnd::TableHead | TagEnd::TableRow) => {
                table.push(std::mem::take(&mut row));
            }
            Event::End(TagEnd::Table) => {
                tables.push(std::mem::take(&mut table));
            }
            _ => {}
        }
    }

    tables
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hexagon::domain::{document::NewDocument, error::Result};

    fn seed_document(kind: Kind, title: &str, date: &str, body: &str) -> Result<Document> {
        NewDocument::new(kind, title.to_string(), body.to_string(), date)?
            .build(1, Status::Accepted)
    }

    fn complete_specification_body() -> &'static str {
        r#"## Context

Define a consistent specification format for functionality. Specifications use the request for comments (RFC) format and include product requirements documents (PRDs) as well as technical change proposals. Authors need a reviewable record of the problem, evaluation criteria, options, chosen design, and adoption approach without a hosted service.

## Requirements and constraints

### Requirements

| ID | Priority | Requirement |
| --- | --- | --- |
| FR-001 | MUST | A specification describes functionality requirements, constraints, and qualitative alternatives. |
| NFR-001 | SHOULD | A specification remains readable and reviewable as plain Markdown in Git. |

### Constraints

| ID | Constraint |
| --- | --- |
| C-001 | The format must work with repository files and require no service or database. |

## Options

- No change: leave proposal formats to individual authors.
- Free-form Markdown: record proposals without required sections or comparison rules.
- Decision-only records: reuse the focused decision format for functionality specifications.
- Makespec format: use shared criteria, an options comparison, and a design for the chosen option.

| Criterion ID | No change | Free-form Markdown | Decision-only records | Makespec format |
| --- | --- | --- | --- | --- |
| FR-001 | Does not meet - Proposals need not capture the required areas. | Does not meet - No structure requires all required areas. | Does not meet - Decisions do not specify functionality. | Fully meets - The format requires functionality criteria, constraints, and comparisons. |
| NFR-001 | Partially meets - Markdown stays readable, but authors lack a shared structure. | Fully meets - Free-form Markdown remains easy to read and diff. | Fully meets - Decisions remain plain Markdown in Git. | Fully meets - The format uses reviewable Markdown tables. |
| C-001 | PASS - It requires no service or database. | PASS - It uses repository files only. | PASS - It uses repository files only. | PASS - The CLI reads and writes local Markdown files. |

**Chosen option:** Makespec format

The chosen format fully meets FR-001 and satisfies the hard constraint. It keeps records portable while making comparison criteria explicit.

## Design

Every specification has YAML front matter containing `id`, `title`, `date`, and `status`. The CLI supplies this metadata and the title heading. The ID prefix determines the document kind: `ADR-` for decisions and `RFC-` for specifications. The filename retains its creation-time slug if the title later changes.

Specification bodies use Context, Requirements and constraints, Options, Design, and Adoption in that order. Context starts with a short proposal summary and explains the problem and scope. Put functional requirements in a `### Requirements` table, adding non-functional requirements only when relevant. Add a separate `### Constraints` table only for genuine hard boundaries. An optional Open questions section may follow Adoption.

An optional References section comes last. Link related decisions and specifications by ID using relative Markdown paths, explain each relationship, and include external sources when relevant. A specification may link to broader or focused specifications instead of duplicating requirements.

Functional requirements use unique `FR-001`-style IDs, and non-functional requirements use `NFR-001`-style IDs. Both use priority (MUST, SHOULD, or MAY). Constraints use unique `C-001` IDs. Options includes candidate descriptions and one comparison table with criteria in rows and options in columns. Include at least two options. Include No change only when it represents a meaningful current-state alternative; omit it when it would add no useful comparison, such as for a greenfield project with no existing capability. When omitting No change, compare at least two distinct approaches that address the same need. Requirement cells use `Does not meet`, `Partially meets`, or `Fully meets`, followed by ` - ` and evidence. Constraint cells use `PASS` or `FAIL`, followed by ` - ` and evidence. The chosen option must fully meet each MUST requirement and pass every constraint. Explain the choice using criterion IDs rather than an aggregate score.

New records start as proposed. Creation checks the initial structure, including at least one functional requirement and a comparison table. Checking a proposal requires all five sections, an assessment of every criterion for every option, an eligible chosen option, and no template placeholders. Incomplete proposals fail checking and cannot be accepted. Proposed records may become accepted or rejected. Accepted records may become deprecated or superseded.

Design describes only the chosen option, including behavior, examples, and failure cases. Add a Risks and mitigations subsection when material risks need explanation. Adoption covers rollout, compatibility, and verification, with migration or rollback when relevant.

### Risks and mitigations

Comparison labels require supporting evidence; the CLI checks structure and eligibility but cannot judge whether an assessment is true. Reviewers must examine the evidence before accepting a proposal.

## Adoption

Create proposals from the bundled template and run `makespec check` after edits. Resolve missing information and validation errors, then request acceptance after review. Verify adoption by exercising creation, checking an incomplete proposal, completing it, and accepting it."#
    }

    const INCOMPLETE_SPECIFICATION_BODY: &str = "## Context\n\nLet users search local records.\n\n## Requirements and constraints\n\n### Requirements\n\n| ID | Priority | Requirement |\n| --- | --- | --- |\n| FR-001 | MUST | Search records by title. |\n\n## Options\n\n| Criterion ID | No change | Local search |\n| --- | --- | --- |\n| FR-001 | | |\n\n**Chosen option:**";

    #[test]
    fn incomplete_proposals_pass_creation_structure_but_fail_readiness_checks() {
        let proposal = specification(INCOMPLETE_SPECIFICATION_BODY, Status::Proposed);

        assert!(validate_document_structure(&proposal).is_empty());
        assert!(
            validate_document(&specification(
                INCOMPLETE_SPECIFICATION_BODY,
                Status::Rejected
            ))
            .is_empty()
        );

        let errors = validate_document(&proposal);

        for expected in [
            "`## Design`",
            "`## Adoption`",
            "chosen option",
            "label and explanation",
        ] {
            assert!(
                errors.iter().any(|error| error.contains(expected)),
                "{errors:?}"
            );
        }

        let body = INCOMPLETE_SPECIFICATION_BODY
        .replace(
            "| FR-001 | | |",
            "| FR-001 | Does not meet - No search exists. | Fully meets - Search matches titles. |",
        )
        .replace("**Chosen option:**", "**Chosen option:** Local search")
        + "\n\n## Design\n\nMatch a query against record titles.\n\n## Adoption\n\nShip the search command and verify title matches.";
        let errors = validate_document(&specification(&body, Status::Proposed));

        assert!(errors.is_empty(), "{errors:?}");
    }

    #[test]
    fn creation_rejects_inconsistent_comparison_structure() {
        for (original, replacement, expected) in [
            (
                "| Criterion ID | No change | Local search |\n| --- | --- | --- |\n| FR-001 | | |",
                "| Criterion ID | Local search |\n| --- | --- |\n| FR-001 | |",
                "at least two option columns",
            ),
            (
                "| FR-001 | MUST | Search records by title. |",
                "",
                "at least one functional requirement",
            ),
            ("| FR-001 | | |", "| FR-002 | | |", "unknown criterion"),
            (
                "| FR-001 | | |",
                "| FR-001 | | |\n| FR-001 | | |",
                "repeats criterion",
            ),
            (
                "| FR-001 | | |",
                "| FR-001 | PASS - Confused labels. | |",
                "invalid requirement label",
            ),
            (
                "**Chosen option:**",
                "**Chosen option:** Missing",
                "chosen option",
            ),
            (
                "### Requirements",
                "### Requirements\n\n### Requirements",
                "duplicate `### Requirements`",
            ),
            (
                "## Options",
                "## Open questions\n\nPending.\n\n## Options",
                "template order",
            ),
        ] {
            let body = INCOMPLETE_SPECIFICATION_BODY.replace(original, replacement);
            let errors = validate_document_structure(&specification(&body, Status::Proposed));

            assert!(
                errors.iter().any(|error| error.contains(expected)),
                "{errors:?}"
            );
        }
    }

    #[test]
    fn complete_specifications_can_compare_two_approaches_without_no_change() {
        let body = complete_specification_body()
            .replace("| --- | --- | --- | --- | --- |", "| --- | --- | --- |")
            .replace(
                "| Criterion ID | No change | Free-form Markdown | Decision-only records | Makespec format |",
                "| Criterion ID | Free-form Markdown | Makespec format |",
            )
            .replace(
                "| FR-001 | Does not meet - Proposals need not capture the required areas. | Does not meet - No structure requires all required areas. | Does not meet - Decisions do not specify functionality. | Fully meets - The format requires functionality criteria, constraints, and comparisons. |",
                "| FR-001 | Does not meet - No structure requires all required areas. | Fully meets - The format requires functionality criteria, constraints, and comparisons. |",
            )
            .replace(
                "| NFR-001 | Partially meets - Markdown stays readable, but authors lack a shared structure. | Fully meets - Free-form Markdown remains easy to read and diff. | Fully meets - Decisions remain plain Markdown in Git. | Fully meets - The format uses reviewable Markdown tables. |",
                "| NFR-001 | Fully meets - Free-form Markdown remains easy to read and diff. | Fully meets - The format uses reviewable Markdown tables. |",
            )
            .replace(
                "| C-001 | PASS - It requires no service or database. | PASS - It uses repository files only. | PASS - It uses repository files only. | PASS - The CLI reads and writes local Markdown files. |",
                "| C-001 | PASS - It uses repository files only. | PASS - The CLI reads and writes local Markdown files. |",
            );
        let errors = validate_document(&specification(&body, Status::Proposed));

        assert!(errors.is_empty(), "{errors:?}");
    }

    #[test]
    fn templates_require_completion_and_specification_candidates() {
        for (kind, body) in [
            (
                Kind::Decision,
                include_str!("../../../.agents/skills/makespec/references/decision-template.md"),
            ),
            (
                Kind::Specification,
                include_str!(
                    "../../../.agents/skills/makespec/references/specification-template.md"
                ),
            ),
        ] {
            let build = |body: &str| {
                NewDocument::new(kind, "Template record".into(), body.into(), "2026-11-09")
                    .unwrap()
                    .build(1, Status::Proposed)
                    .unwrap()
            };
            let mut body = body.to_string();

            if kind == Kind::Specification {
                let errors = validate_document_structure(&build(&body));

                assert_eq!(errors, ["`## Options` is missing its comparison table"]);

                body = body
                    .replace(
                        "## Options",
                        "## Options\n\n| Criterion ID | List view | Card view |\n| --- | --- | --- |\n| FR-001 | | |\n| NFR-001 | | |\n| C-001 | | |",
                    )
                    .replace("Selected candidate", "List view");
            }

            let errors = validate_document_structure(&build(&body));

            assert!(errors.is_empty(), "{errors:?}");
            assert!(
                validate_document(&build(&body))
                    .iter()
                    .any(|error| error.contains("unresolved template placeholder"))
            );
        }
    }

    #[test]
    fn references_are_optional_unique_nonempty_and_in_template_order() {
        let references = "## References\n\n- [ADR-0001: Use Makespec to manage decisions and specifications](../decisions/0001-use-makespec-to-manage-decisions-and-specifications.md) adopts the workflow.";

        for (kind, body) in [
            (
                Kind::Decision,
                "## Context\n\nContributors need a focused choice.\n\n## Decision\n\nUse the proposed approach.\n\n## Consequences\n\nKeep the decision in Git.".to_string(),
            ),
            (
                Kind::Specification,
                format!(
                    "{}\n\n## Open questions\n\nWhich follow-up metrics would help?",
                    complete_specification_body()
                ),
            ),
        ] {
            for (body, expected_error) in [
                (body.clone(), None),
                (format!("{body}\n\n{references}"), None),
                (
                    format!("{body}\n\n## References\n"),
                    Some("`## References` must contain content"),
                ),
                (
                    format!("{body}\n\n{references}\n\n{references}"),
                    Some("duplicate `## References`"),
                ),
                (format!("{references}\n\n{body}"), Some("template order")),
            ] {
                let document =
                    seed_document(kind, "Reference validation", "2026-11-09", &body).unwrap();
                let errors = validate_document(&document);

                if let Some(expected) = expected_error {
                    assert!(
                        errors.iter().any(|error| error.contains(expected)),
                        "{kind}: {errors:?}"
                    );
                } else {
                    assert!(errors.is_empty(), "{kind}: {errors:?}");
                }
            }
        }

        let body = format!(
            "{}\n\n{references}\n\n## Open questions\n\nWhich follow-up metrics would help?",
            complete_specification_body()
        );
        let errors = validate_document(&specification(&body, Status::Proposed));

        assert!(
            errors.iter().any(|error| error.contains("template order")),
            "{errors:?}"
        );
    }

    #[test]
    fn specification_comparisons_validate_descriptions_labels_and_chosen_option_eligibility() {
        assert!(
            validate_document(&specification(
                complete_specification_body(),
                Status::Proposed
            ))
            .is_empty()
        );

        for (original, replacement, expected, valid_structure) in [
            (
                "Fully meets - The format requires functionality criteria, constraints, and comparisons.",
                "Does not meet - The format requires functionality criteria, constraints, and comparisons.",
                "chosen option does not fully meet a MUST requirement",
                true,
            ),
            (
                "PASS - The CLI reads and writes local Markdown files.",
                "FAIL - The CLI reads and writes local Markdown files.",
                "chosen option fails a constraint",
                true,
            ),
            (
                "Fully meets - The format requires functionality criteria, constraints, and comparisons.",
                "3 - The format requires functionality criteria, constraints, and comparisons.",
                "invalid requirement label `3` for `FR-001`",
                false,
            ),
            (
                "| FR-001 | MUST | A specification describes functionality requirements, constraints, and qualitative alternatives. |",
                "| FR-001 | MUST | |",
                "needs a description",
                false,
            ),
        ] {
            let body = complete_specification_body().replace(original, replacement);
            let errors = validate_document(&specification(&body, Status::Proposed));

            assert!(
                errors.iter().any(|error| error.contains(expected)),
                "{errors:?}"
            );
            assert_eq!(
                validate_document_structure(&specification(&body, Status::Proposed)).is_empty(),
                valid_structure
            );
        }
    }

    #[test]
    fn specification_reports_requirement_and_constraint_errors_together() {
        let body = complete_specification_body()
            .replace(
                "| FR-001 | MUST | A specification describes functionality requirements, constraints, and qualitative alternatives. |",
                "| FR-001 | MUST | |",
            )
            .replace(
                "PASS - The CLI reads and writes local Markdown files.",
                "FAIL - The CLI reads and writes local Markdown files.",
            );
        let errors = validate_document(&specification(&body, Status::Proposed));

        assert!(
            errors
                .iter()
                .any(|error| error == "criterion `FR-001` needs a description")
        );
        assert!(
            errors
                .iter()
                .any(|error| error == "chosen option fails a constraint")
        );
    }

    #[test]
    fn decision_requires_nygard_sections_except_body_status() {
        let body =
            "## Context\n\nIssue.\n\n## Decision\n\nChoice.\n\n## Consequences\n\nTrade-off.";
        let with_status = format!("## Status\n\nproposed\n\n{body}");
        let decision = |body: &str| {
            seed_document(Kind::Decision, "Use a focused record", "2026-11-09", body).unwrap()
        };

        assert!(validate_document(&decision(body)).is_empty());
        assert!(
            validate_document(&decision(&with_status))
                .iter()
                .any(|error| error.contains("status belongs only"))
        );
    }

    #[test]
    fn rendered_heading_preserves_markdown_special_characters_in_title() {
        let body =
            "## Context\n\nIssue.\n\n## Decision\n\nChoice.\n\n## Consequences\n\nTrade-off.";
        let title = "Choose [links](safely) and `code`";
        let document = seed_document(Kind::Decision, title, "2026-11-09", body).unwrap();

        assert!(validate_document(&document).is_empty());
    }

    fn specification(body: &str, status: Status) -> Document {
        NewDocument::new(
            Kind::Specification,
            "Local search".into(),
            body.into(),
            "2026-11-09",
        )
        .unwrap()
        .build(1, status)
        .unwrap()
    }

    const GROUPED_SPECIFICATION: &str = r#"## Requirements and constraints

### Requirements

| ID | Priority | Requirement |
| --- | --- | --- |
| FR-001 | MUST | Users can publish offers. |
| NFR-001 | MUST | Clients support the required platforms. |

### Constraints

| ID | Constraint |
| --- | --- |
| C-001 | Use no AI providers. |

## Options

### User experience

| Criterion ID | Moderated offers | Direct offers |
| --- | --- | --- |
| FR-001 | Fully meets - Reviewed offers are published. | Fully meets - Users publish immediately. |
| C-001 | PASS - Review is manual. | PASS - Publication is deterministic. |

**Chosen option:** Moderated offers

### Technical stack

| Criterion ID | Flutter | React Native | Native clients |
| --- | --- | --- | --- |
| NFR-001 | Fully meets - Targets all required platforms. | Fully meets - Includes a web client. | Fully meets - Separate clients cover each platform. |
| C-001 | PASS - No AI dependency. | PASS - No AI dependency. | PASS - No AI dependency. |

**Chosen option:** Flutter
"#;

    #[test]
    fn specification_themes_validate_local_choices_and_collective_coverage() {
        let headings = collect_headings(GROUPED_SPECIFICATION);
        let errors = validate_specification_tables(GROUPED_SPECIFICATION, &headings, true);

        assert!(errors.is_empty(), "{errors:?}");
    }

    #[test]
    fn specification_themes_reject_incomplete_or_ineligible_choices() {
        for (from, to, expected) in [
            (
                "**Chosen option:** Flutter",
                "",
                "must name a chosen option",
            ),
            (
                "**Chosen option:** Flutter",
                "**Chosen option:** Moderated offers",
                "must name a chosen option",
            ),
            (
                "Fully meets - Targets all required platforms.",
                "Partially meets - Missing a required platform.",
                "does not fully meet a MUST",
            ),
            (
                "PASS - No AI dependency.",
                "FAIL - Requires an AI provider.",
                "fails a constraint",
            ),
            (
                "| NFR-001 | Fully meets - Targets all required platforms. | Fully meets - Includes a web client. | Fully meets - Separate clients cover each platform. |",
                "",
                "comparison has no row for `NFR-001`",
            ),
            (
                "### Technical stack",
                "### User experience",
                "unique, non-empty",
            ),
            (
                "**Chosen option:** Flutter",
                "**Chosen option:** Flutter\n\n**Chosen option:** Native clients",
                "at most one chosen option",
            ),
            ("### Technical stack", "", "exactly one canonical table"),
            ("### User experience", "", "inside a named theme"),
            (
                "## Options",
                "## Options\n\n### Infrastructure\n\n| Criterion ID | Hosted | Self-hosted |\n| --- | --- | --- |\n\n**Chosen option:** Hosted",
                "must assess at least one criterion",
            ),
            (
                "| NFR-001 | Fully meets",
                "| NFR-099 | Fully meets",
                "unknown criterion `NFR-099`",
            ),
        ] {
            let body = GROUPED_SPECIFICATION.replace(from, to);
            let errors = validate_specification_tables(&body, &collect_headings(&body), true);

            assert!(
                errors.iter().any(|error| error.contains(expected)),
                "expected {expected:?}, got {errors:?}"
            );
        }
    }

    #[test]
    fn comparison_option_count_has_a_minimum_but_no_fixed_target() {
        let criteria = BTreeMap::from([("FR-001".into(), Criterion::Requirement("MUST".into()))]);

        for count in 1..=5 {
            let mut headers = vec!["Criterion ID".into()];
            let mut row = vec!["FR-001".into()];

            for number in 1..=count {
                headers.push(format!("Approach {number}"));
                row.push("Fully meets - Supports publication.".into());
            }

            let mut errors = Vec::new();

            Comparison {
                criteria: &criteria,
                complete: true,
            }
            .validate(
                &[vec![headers, row]],
                "**Chosen option:** Approach 1",
                &mut errors,
            );

            assert_eq!(errors.is_empty(), count >= 2, "{errors:?}");
        }
    }

    #[test]
    fn section_extraction_respects_nested_headings_and_code_examples() {
        let markdown = "## Context\n\nExample:\n\n```md\n## Options\n```\n\nStill context.\n\n## Requirements and constraints\n\n### Requirements\n\nBehavior.\n\n### Constraints\n\nLimits.\n\n## Options\n\nChoices.";
        let headings = collect_headings(markdown);

        assert!(section_text(markdown, &headings, "Context").contains("Still context."));
        assert_eq!(
            section_text(markdown, &headings, "Requirements").trim(),
            "Behavior."
        );
        assert_eq!(
            section_text(markdown, &headings, "Constraints").trim(),
            "Limits."
        );
        assert_eq!(
            section_text(markdown, &headings, "Options").trim(),
            "Choices."
        );
    }
}
