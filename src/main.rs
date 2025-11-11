use std::fs::File;
use std::io::Write;
use workflows_rs::{Workflow, Step};

fn main() -> Result<(), Box<dyn std::error::Error>> {

    
    let wf = Workflow::new()
    .step(
        Step::call("get_time", "http.get")
            .with_arg("url", "https://example.com")
            .with_result("return_result")
    );
    let yaml_str = wf.to_yaml();
    println!("{}", yaml_str);
    let mut file = File::create("workflow.yaml")?;
    file.write_all(yaml_str.as_bytes())?;

    Ok(())
}
