use workflows_rs::{Except, Step, Steps, Workflow};

fn main() {
    let try_steps = Steps::new()
        .step(Step::call("call_http_get", "http.get").with_arg("url", "https://httpstat.us/404"));

    let except_steps = Steps::new().step(Step::return_step("return_error", "${e}"));

    let except = Except {
        r#as: "e".to_string(),
        steps: except_steps,
    };

    let wf = Workflow::new().step(
        Step::try_step("my_try_step", try_steps)
            .with_retry("${http.default_retry_non_idempotent}")
            .with_except(except),
    );

    println!("{}", wf.to_yaml());
}
