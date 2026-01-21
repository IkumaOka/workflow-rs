use workflows_rs::{Step, Workflow};

fn main() {
    let wf = Workflow::new()
        .step(
            Step::call("first_step", "http.get")
                .with_arg("url", "https://www.example.com/callA")
                .with_result("first_result"),
        )
        .step(
            Step::switch("where_to_jump")
                .with_condition("${first_result.body.SomeField < 10}", "small")
                .with_condition("${first_result.body.SomeField < 100}", "medium")
                .with_next("large"),
        )
        .step(
            Step::call("small", "http.get")
                .with_arg("url", "https://www.example.com/SmallFunc")
                .with_next("end"),
        )
        .step(
            Step::call("medium", "http.get")
                .with_arg("url", "https://www.example.com/MediumFunc")
                .with_next("end"),
        )
        .step(
            Step::call("large", "http.get")
                .with_arg("url", "https://www.example.com/LargeFunc")
                .with_next("end"),
        );

    let yaml_str = wf.to_yaml();
    println!("{}", yaml_str);
}
