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
pub struct SwitchCase {
    pub condition: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next: Option<String>,
    #[serde(flatten, skip_serializing_if = "Option::is_none")]
    pub steps: Option<Steps>,
    #[serde(flatten, skip_serializing_if = "Option::is_none")]
    pub body: Option<Box<StepBody>>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(untagged)]
pub enum RetryPolicy {
    Definition(String),
    Config(RetryConfig),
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
        #[serde(skip_serializing_if = "Option::is_none")]
        next: Option<String>,
    },
    Switch {
        switch: Vec<SwitchCase>,
        #[serde(skip_serializing_if = "Option::is_none")]
        next: Option<String>,
    },
    Try {
        r#try: Steps,
        #[serde(skip_serializing_if = "Option::is_none")]
        retry: Option<RetryPolicy>,
        #[serde(skip_serializing_if = "Option::is_none")]
        except: Option<Except>,
        #[serde(skip_serializing_if = "Option::is_none")]
        next: Option<String>,
    },
    Raise {
        raise: serde_yaml::Value,
    },
}

impl From<&str> for RetryPolicy {
    fn from(s: &str) -> Self {
        RetryPolicy::Definition(s.to_string())
    }
}

#[derive(Debug, Serialize, Deserialize)]
pub struct RetryConfig {
    pub predicate: String,
    pub max_retries: u32,
    pub backoff: Backoff,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Backoff {
    pub initial_delay: u32,
    pub max_delay: u32,
    pub multiplier: u32,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Except {
    #[serde(rename = "as")]
    pub r#as: String,
    #[serde(flatten)]
    pub steps: Steps,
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
        let next_val = Some(next.to_string());
        match body {
            StepBody::Call { next: n, .. } => *n = next_val,
            StepBody::Switch { next: n, .. } => *n = next_val,
            StepBody::Assign { next: n, .. } => *n = next_val,
            StepBody::Try { next: n, .. } => *n = next_val,
            _ => {}
        }
        self
    }

    pub fn assign<S: Into<String>>(
        step_name: S,
        assigns: Vec<(String, serde_yaml::Value)>,
    ) -> Self {
        Step {
            inner: HashMap::from([(
                step_name.into(),
                StepBody::Assign {
                    assigns,
                    next: None,
                },
            )]),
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
            switch.push(SwitchCase {
                condition: condition.to_string(),
                next: Some(next.to_string()),
                steps: None,
                body: None,
            });
        }
        self
    }

    pub fn with_switch_case(mut self, case: SwitchCase) -> Self {
        let (_, body) = self.inner.iter_mut().next().unwrap();
        if let StepBody::Switch { switch, .. } = body {
            switch.push(case);
        }
        self
    }

    pub fn raise_step(name: &str, error: impl Into<serde_yaml::Value>) -> Self {
        let mut inner = HashMap::new();
        inner.insert(
            name.to_string(),
            StepBody::Raise {
                raise: error.into(),
            },
        );
        Step { inner }
    }

    pub fn try_step(name: &str, steps: Steps) -> Self {
        let mut inner = HashMap::new();
        inner.insert(
            name.to_string(),
            StepBody::Try {
                r#try: steps,
                retry: None,
                except: None,
                next: None,
            },
        );
        Step { inner }
    }

    pub fn with_retry(mut self, policy: impl Into<RetryPolicy>) -> Self {
        let (_, body) = self.inner.iter_mut().next().unwrap();
        if let StepBody::Try { retry, .. } = body {
            *retry = Some(policy.into());
        }
        self
    }

    pub fn with_except(mut self, except: Except) -> Self {
        let (_, body) = self.inner.iter_mut().next().unwrap();
        if let StepBody::Try { except: e, .. } = body {
            *e = Some(except);
        }
        self
    }
}
