use tessera_corpus::MemorySource;
use tessera_graph::unproven;

use crate::support::sections;

const THINGS: &str = concat!(
    "entities:\n",
    "  - entity: Thing\n",
    "    from: {files: ['things.txt'], take: '(?<k>[a-z]+) (?<n>[0-9]+)(?<t>[^\\n]*)', give: '$k'}\n",
    "    set: {size: '$n', label: '$t'}\n",
);

const LABELLED: &str = "shapes:\n  - shape: labelled\n    on: {class: Thing}\n    must:\n      - {has: label, message: has no label}\n";

fn proven(rules: &str, project: &MemorySource) -> Vec<String> {
    let rules = sections(rules);
    unproven(project, &rules.entities, &rules.shapes, &rules.faults, &[], None).expect("a project that is read")
}

fn edit(shape: &str, file: &str, find: &str, replace: &str) -> String {
    format!("faults:\n  - {{shape: {shape}, file: {file}, find: '{find}', replace: '{replace}'}}\n")
}

#[test]
fn unproven_finds_nothing_when_the_fault_is_noticed() {
    let project = MemorySource::new([("things.txt", "alpha 3 first\nbeta 9 second\n")]);
    let rules = format!("{THINGS}{LABELLED}{}", edit("labelled", "things.txt", "alpha 3 first", "alpha 3"));
    assert_eq!(proven(&rules, &project).len(), 0);
}

#[test]
fn unproven_names_a_shape_with_no_fault() {
    let project = MemorySource::new([("things.txt", "alpha 3 first\n")]);
    assert_eq!(proven(&format!("{THINGS}{LABELLED}"), &project), ["labelled: no injected fault"]);
}

#[test]
fn unproven_takes_an_exempt_fault_as_a_fault() {
    let project = MemorySource::new([("things.txt", "alpha 3 first\n")]);
    let exempt = "faults:\n  - {shape: labelled, none: no edit of the project can do it}\n";
    assert_eq!(proven(&format!("{THINGS}{LABELLED}{exempt}"), &project).len(), 0);
}

#[test]
fn unproven_names_a_fault_that_goes_unnoticed() {
    let project = MemorySource::new([("things.txt", "alpha 3 first\nbeta 9 second\n")]);
    let rules = format!("{THINGS}{LABELLED}{}", edit("labelled", "things.txt", "second", "third"));
    assert_eq!(proven(&rules, &project), ["labelled: its injected fault goes unnoticed"]);
}

#[test]
fn unproven_does_not_take_a_violation_that_was_there_as_noticed() {
    let project = MemorySource::new([("things.txt", "alpha 3\nbeta 9 second\n")]);
    let same = format!("{THINGS}{LABELLED}{}", edit("labelled", "things.txt", "alpha 3", "alpha 4"));
    assert_eq!(proven(&same, &project), ["labelled: its injected fault goes unnoticed"]);
    let new = format!("{THINGS}{LABELLED}{}", edit("labelled", "things.txt", "9 second", "9"));
    assert_eq!(proven(&new, &project).len(), 0);
}

#[test]
fn unproven_edits_only_the_first_place_the_text_is_found() {
    let project = MemorySource::new([("things.txt", "alpha 3 first\nbeta 9 first\n")]);
    let rules = format!("{THINGS}{LABELLED}{}", edit("labelled", "things.txt", " first", ""));
    assert_eq!(proven(&rules, &project).len(), 0);
}

#[test]
fn unproven_names_a_file_that_is_not_in_the_project() {
    let project = MemorySource::new([("things.txt", "alpha 3 first\n")]);
    let rules = format!("{THINGS}{LABELLED}{}", edit("labelled", "gone.txt", "alpha", "beta"));
    assert_eq!(proven(&rules, &project), ["labelled: the graph: gone.txt does not hold \"alpha\""]);
}

#[test]
fn unproven_names_a_text_that_is_not_in_the_file() {
    let project = MemorySource::new([("things.txt", "alpha 3 first\n")]);
    let rules = format!("{THINGS}{LABELLED}{}", edit("labelled", "things.txt", "omega", "beta"));
    assert_eq!(proven(&rules, &project), ["labelled: the graph: things.txt does not hold \"omega\""]);
}

#[test]
fn unproven_names_a_project_that_cannot_be_judged() {
    let project = MemorySource::new([("things.txt", "alpha 3 first\n")]);
    let broken = THINGS.replace("(?<k>", "(").replace("give: '$k'", "give: 'x'").replace("[0-9]+)", "[0-9]+");
    let rules = format!("{broken}{LABELLED}{}", edit("labelled", "things.txt", "alpha", "beta"));
    let problems = proven(&rules, &project);
    assert_eq!(problems.len(), 1);
    assert!(problems[0].starts_with("labelled: the regex "), "{problems:?}");
}

#[test]
fn unproven_judges_each_shape_by_the_entries_that_matter_to_it() {
    let project = MemorySource::new([("things.txt", "alpha 3 first\n"), ("others.txt", "x 1\n")]);
    let others = concat!(
        "  - entity: Other\n",
        "    from: {files: ['others.txt'], take: '(?<k>[a-z]+) (?<n>[0-9]+)', give: '$k'}\n",
        "    set: {size: '$n'}\n",
        "  - entity: Noise\n",
        "    from: {files: ['things.txt'], take: '(', give: 'x'}\n",
    );
    let sized = "shapes:\n  - shape: sized\n    on: {subjectsOf: size}\n    must:\n      - {has: label, message: has no label}\n";
    let rules = format!("{THINGS}{others}{sized}{}", edit("sized", "others.txt", "x 1", "y 1"));
    assert_eq!(proven(&rules, &project).len(), 0);
}

#[test]
fn unproven_follows_the_properties_a_select_names() {
    let project = MemorySource::new([("things.txt", "alpha 3\n"), ("weights.txt", "alpha 1\n")]);
    let entries = concat!(
        "entities:\n",
        "  - entity: Thing\n",
        "    from: {files: ['things.txt'], take: '(?<k>[a-z]+)', give: '$k'}\n",
        "    links: {ref: {to: Weighed, key: '$k'}}\n",
        "  - entity: Weighed\n",
        "    from: {files: ['weights.txt'], take: '(?<k>[a-z]+) (?<n>[0-9]+)', give: '$k'}\n",
        "    set: {weight: '$n'}\n",
        "    number: [weight]\n",
        "  - entity: Noise\n",
        "    from: {files: ['things.txt'], take: '(', give: 'x'}\n",
        "    set: {ignored: '1'}\n",
    );
    let select = concat!(
        "SELECT $this ?value WHERE { $this rx:ref ?o . ?o rx:weight ?value ",
        "FILTER(?value > 5 || str(?value) = \"xrx:ignored\" || str(?value) = \"rx: \") }",
    );
    let shapes = format!("shapes:\n  - shape: light\n    on: {{class: Thing}}\n    must:\n      - {{select: '{select}', message: heavy}}\n");
    let rules = format!("{entries}{shapes}{}", edit("light", "weights.txt", "alpha 1", "alpha 9"));
    assert_eq!(proven(&rules, &project).len(), 0);
}

#[test]
fn unproven_judges_each_fault_of_each_shape() {
    let project = MemorySource::new([("things.txt", "alpha 3 first\nbeta 9 second\n")]);
    let shapes = format!("{LABELLED}  - shape: sized\n    on: {{class: Thing}}\n    must:\n      - {{has: size, message: has no size}}\n");
    let faults = concat!(
        "faults:\n",
        "  - {shape: labelled, file: things.txt, find: 'alpha 3 first', replace: 'alpha 3'}\n",
        "  - {shape: sized, file: things.txt, find: 'second', replace: 'third'}\n",
    );
    assert_eq!(
        proven(&format!("{THINGS}{shapes}{faults}"), &project),
        ["sized: its injected fault goes unnoticed"]
    );
}
