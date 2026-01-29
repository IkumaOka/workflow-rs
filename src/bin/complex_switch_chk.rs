use workflows_rs::{Step, Steps, SwitchCase, Workflow};

fn main() {
    let wf = Workflow::new()
        .step(
            Step::switch("check_condition")
                .with_switch_case(SwitchCase {
                    condition: "${e.code == 409}".to_string(),
                    next: None,
                    steps: Some(Steps::new().step(Step::return_step("skip", "Skipped"))),
                    body: None,
                })
                .with_condition("${e.code == 404}", "decide_sql_file"),
        )
        .step(Step::raise_step("raise_error", "${e}"));

    println!("{}", wf.to_yaml());
}
