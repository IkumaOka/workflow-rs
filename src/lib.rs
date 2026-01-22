use serde::{Deserialize, Serialize};
use serde_yaml;
use std::collections::HashMap;

#[derive(Debug, Serialize, Deserialize)]
pub struct Workflow {
    pub main: Steps,
    #[serde(flatten)]
    pub subworkflows: HashMap<String, Steps>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Steps {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub params: Option<HashMap<String, serde_yaml::Value>>,
    pub steps: Vec<Step>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Step {
    #[serde(flatten)]
    pub inner: HashMap<String, StepBody>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Assign {
    pub var: String,
    pub value: serde_yaml::Value,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct SwitchCondition {
    pub condition: String,
    pub next: String,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(untagged)]
pub enum StepBody {
    Call {
        call: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        args: Option<HashMap<String, serde_yaml::Value>>,
        #[serde(skip_serializing_if = "Option::is_none")]
        result: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        next: Option<String>,
    },
    Return {
        r#return: serde_yaml::Value,
    },
    Assign {
        assigns: Vec<(String, serde_yaml::Value)>,
    },
    Switch {
        switch: Vec<SwitchCondition>,
        #[serde(skip_serializing_if = "Option::is_none")]
        next: Option<String>,
    },
}

impl Workflow {
    pub fn new() -> Self {
        Self {
            main: Steps::new(),
            subworkflows: HashMap::new(),
        }
    }

    pub fn params(mut self, params: HashMap<String, serde_yaml::Value>) -> Self {
        self.main = self.main.params(params);
        self
    }

    pub fn step(mut self, step: Step) -> Self {
        self.main = self.main.step(step);
        self
    }

    pub fn add_subworkflow(mut self, name: impl Into<String>, steps: Steps) -> Self {
        self.subworkflows.insert(name.into(), steps);
        self
    }

    pub fn to_yaml(&self) -> String {
        serde_yaml::to_string(&self).unwrap()
    }
}

impl Steps {
    pub fn new() -> Self {
        Self {
            params: None,
            steps: vec![],
        }
    }

    pub fn params(mut self, params: HashMap<String, serde_yaml::Value>) -> Self {
        self.params = Some(params);
        self
    }

    pub fn step(mut self, step: Step) -> Self {
        self.steps.push(step);
        self
    }
}

impl Step {
    pub fn call(name: &str, call: &str) -> Self {
        let mut inner = HashMap::new();
        inner.insert(
            name.to_string(),
            StepBody::Call {
                call: call.to_string(),
                args: None,
                result: None,
                next: None,
            },
        );
        Step { inner }
    }

    pub fn with_arg(mut self, key: &str, value: impl Into<serde_yaml::Value>) -> Self {
        let (_, body) = self.inner.iter_mut().next().unwrap();
        if let StepBody::Call { args, .. } = body {
            let map = args.get_or_insert_with(HashMap::new);
            map.insert(key.to_string(), value.into());
        }
        self
    }

    pub fn with_next(mut self, next: &str) -> Self {
        let (_, body) = self.inner.iter_mut().next().unwrap();
        if let StepBody::Call { next: n, .. } = body {
            *n = Some(next.to_string());
        } else if let StepBody::Switch { next: n, .. } = body {
            *n = Some(next.to_string());
        }
        self
    }

    pub fn assign<S: Into<String>>(
        step_name: S,
        assigns: Vec<(String, serde_yaml::Value)>,
    ) -> Self {
        Step {
            inner: HashMap::from([(step_name.into(), StepBody::Assign { assigns })]),
        }
    }

    pub fn with_result(mut self, result: &str) -> Self {
        let (_, body) = self.inner.iter_mut().next().unwrap();
        if let StepBody::Call { result: n, .. } = body {
            *n = Some(result.to_string());
        }
        self
    }

    pub fn return_step(name: &str, value: impl Into<serde_yaml::Value>) -> Self {
        let mut inner = HashMap::new();
        inner.insert(
            name.to_string(),
            StepBody::Return {
                r#return: value.into(),
            },
        );
        Step { inner }
    }

    pub fn switch(name: &str) -> Self {
        let mut inner = HashMap::new();
        inner.insert(
            name.to_string(),
            StepBody::Switch {
                switch: vec![],
                next: None,
            },
        );
        Step { inner }
    }

    pub fn with_condition(mut self, condition: &str, next: &str) -> Self {
        let (_, body) = self.inner.iter_mut().next().unwrap();
        if let StepBody::Switch { switch, .. } = body {
            switch.push(SwitchCondition {
                condition: condition.to_string(),
                next: next.to_string(),
            });
        }
        self
    }
}
