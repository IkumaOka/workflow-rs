use workflows_rs::{Step, Steps, Workflow};

fn main() {
    let try_steps = Steps::new()
        .step(Step::call("call_http_get", "http.get").with_arg("url", "https://httpstat.us/404"));

    let wf = Workflow::new().step(
        Step::try_step("my_try_step", try_steps).with_retry("${http.default_retry_non_idempotent}"),
    );

    println!("{}", wf.to_yaml());
}
