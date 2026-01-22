use std::collections::HashMap;
use workflows_rs::{Step, Steps, Workflow};

fn main() {
    let subworkflow = Steps::new()
        .params(HashMap::from([
            ("first_name".to_string(), serde_yaml::Value::Null),
            ("last_name".to_string(), serde_yaml::Value::Null),
            ("country".to_string(), "England".into()),
        ]))
        .step(Step::return_step(
            "prepareMessage",
            "${ \"Hello \" + first_name + \" \" + last_name + \" from \" + country + \".\" }",
        ));

    let wf = Workflow::new()
        .step(
            Step::call("call_subworkflow", "name_message")
                .with_arg("first_name", "Ada")
                .with_arg("last_name", "Lovelace")
                .with_result("output"),
        )
        .step(
            Step::call("call_subworkflow2", "name_message")
                .with_arg("first_name", "Sherlock")
                .with_arg("last_name", "Holmes")
                .with_result("output2"),
        )
        .step(Step::return_step(
            "return_message",
            "${output + \" \" + output2}",
        ))
        .add_subworkflow("name_message", subworkflow);

    println!("{}", wf.to_yaml());
}
