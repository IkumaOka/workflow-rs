use std::collections::HashMap;
use std::fs::File;
use std::io::Write;
use workflows_rs::{Step, Workflow};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let wf = Workflow::new()
        .params(HashMap::from([(
            "url".to_string(),
            "https://example.com".into(),
        )]))
        .step(
            Step::call("get_time", "http.get")
                .with_arg("url", "${url}")
                .with_result("return_result"),
        );
    let yaml_str = wf.to_yaml();
    println!("{}", yaml_str);
    let mut file = File::create("workflow.yaml")?;
    file.write_all(yaml_str.as_bytes())?;

    Ok(())
}
