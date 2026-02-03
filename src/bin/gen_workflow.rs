use std::collections::HashMap;
use std::fs::File;
use std::io::Write;
use workflows_rs::{Except, Step, Steps, SwitchCase, Workflow};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut wf = Workflow::new()
        .params(HashMap::from([("input".to_string(), "input".into())]))
        .step(Step::assign(
            "init",
            vec![
                (
                    "project_id".to_string(),
                    "${sys.get_env(\"GOOGLE_CLOUD_PROJECT_ID\")}".into(),
                ),
                (
                    "id".to_string(),
                    "${sys.get_env(\"GOOGLE_CLOUD_WORKFLOW_EXECUTION_ID\")}".into(),
                ),
                (
                    "token".to_string(),
                    "${sys.get_env(\"GOOGLE_CLOUD_WORKFLOW_EXECUTION_ID\")}".into(),
                ),
                (
                    "bucket".to_string(),
                    "${sys.get_env(\"GCS_BUCKET_NAME\")}".into(),
                ),
                (
                    "origin_project".to_string(),
                    "${input.table_origin.project}".into(),
                ),
                (
                    "origin_dataset".to_string(),
                    "${input.table_origin.dataset}".into(),
                ),
                (
                    "origin_table".to_string(),
                    "${input.table_origin.id}".into(),
                ),
                (
                    "snapshot_project".to_string(),
                    "${input.table_snapshot.project}".into(),
                ),
                (
                    "snapshot_dataset".to_string(),
                    "${input.table_snapshot.dataset}".into(),
                ),
                (
                    "snapshot_table".to_string(),
                    "${input.table_snapshot.id}".into(),
                ),
                (
                    "filters".to_string(),
                    "${input.filters.filter_clause}".into(),
                ),
                (
                    "query_params".to_string(),
                    "${input.filters.params}".into(),
                ),
                ("import_type".to_string(), "${input.import_type}".into()),
                ("site_id".to_string(), "${input.site_id}".into()),
                ("owner".to_string(), "${input.owner}".into()),
                (
                    "file_source_type".to_string(),
                    "${input.file_source.type}".into(),
                ),
                (
                    "gcs_url".to_string(),
                    "${input.file_source.path}".into(),
                ),
            ],
        ))
        .step(
            Step::call("start_item_mst_import", "import_log_start")
                .with_arg("id", "${id}")
                .with_arg("site_id", "${site_id}")
                .with_arg("import_type", "${import_type}")
                .with_arg("file_source_type", "${file_source_type}"),
        )
        .step(Step::try_step(
            "try_acquire_lock",
            Steps::new().step(
                Step::call("acquire_lock", "acquire_lock")
                    .with_arg("site_id", "${site_id}")
                    .with_arg("owner", "${owner}"),
            ),
        ).with_except(Except {
            r#as: "e".to_string(),
            steps: Steps::new()
                .step(
                    Step::switch("acquire_lock_known_erros")
                        .with_switch_case(SwitchCase {
                            condition: "${e.code == 409}".to_string(),
                            next: None,
                            steps: Some(Steps::new()
                                .step(Step::call("log_message", "sys.log")
                                    .with_arg("data", "${e.body.message}")
                                    .with_arg("severity", "WARNING"))
                                .step(Step::call("write_skipped_log", "import_log_another_import_in_progress")
                                    .with_arg("id", "${id}"))
                                .step(Step::return_step("skip_workflow", "Other item mst import is working. skipped."))
                            ),
                            body: None,
                        })
                )
                .step(
                    Step::call("write_system_error_for_acquire_lock", "handle_system_error")
                        .with_arg("id", "${id}")
                        .with_arg("message", "${e.message}")
                )
                .step(Step::raise_step("acquire_lock_unhandled_errors", "${e}")),
        }))
        .step(
            Step::switch("trigger_file_import_job")
                .with_switch_case(SwitchCase {
                    condition: "${import_type == \"file\"}".to_string(),
                    next: Some("get_table_origin".to_string()),
                    steps: None, 
                    body: Some(Box::new(workflows_rs::StepBody::Try {
                        r#try: Steps::new().step(
                            Step::call("call_run_job", "googleapis.run.v2.projects.locations.jobs.run")
                                .with_arg("name", "${ \"projects/\" + project_id + \"/locations/asia-northeast1/jobs/file-import-job\" }")
                                .with_arg("body", serde_yaml::from_str::<serde_yaml::Value>(r#"
                                    overrides:
                                        containerOverrides:
                                            args:
                                                - ${site_id}
                                                - ${sys.get_env("GOOGLE_CLOUD_WORKFLOW_EXECUTION_ID")}
                                                - ${file_source_type}
                                                - ${gcs_url}
                                    connector_params:
                                        timeout: 600
                                "#).unwrap())
                                .with_result("runResult")
                        ),
                        retry: None,
                        except: Some(Except {
                            r#as: "e".to_string(),
                            steps: Steps::new()
                                .step(
                                    Step::call("write_file_import_error", "handle_system_error")
                                        .with_arg("id", "${id}")
                                        .with_arg("message", "${\"import failed because of file import error. \" + e.message}")
                                        .with_next("end_workflow")
                                )
                        }),
                        next: Some("get_table_origin".to_string()),
                    })),
                })
        )
        .step(
            Step::try_step(
                "get_table_origin",
                Steps::new().step(
                    Step::call("get_table_origin_call", "googleapis.bigquery.v2.tables.get")
                        .with_arg("projectId", "${input.table_origin.project}")
                        .with_arg("datasetId", "${input.table_origin.dataset}")
                        .with_arg("tableId", "${input.table_origin.id}")
                        .with_result("table_metadata_origin")
                )
            ).with_except(Except {
                r#as: "e".to_string(),
                steps: Steps::new()
                    .step(
                        Step::call("write_table_origin_error_log", "handle_system_error")
                            .with_arg("id", "${id}")
                            .with_arg("message", "import failed because item_mst not found.")
                            .with_next("end_workflow")
                    )
            })
        )
        .step(
             Step::try_step(
                "get_table_metadata_snapshot",
                Steps::new().step(
                    Step::call("get_table_metadata_snapshot_call", "googleapis.bigquery.v2.tables.get")
                        .with_arg("projectId", "${input.table_snapshot.project}")
                        .with_arg("datasetId", "${input.table_snapshot.dataset}")
                        .with_arg("tableId", "${input.table_snapshot.id}")
                        .with_result("table_metadata_snapshot")
                )
            ).with_except(Except {
                r#as: "e".to_string(),
                steps: Steps::new()
                    .step(
                        Step::switch("known_erros")
                            .with_condition("${e.code == 404}", "decide_sql_file")
                    )
                    .step(
                        Step::call("unhandled_exception", "handle_system_error")
                            .with_arg("id", "${id}")
                            .with_arg("message", "import failed because item_mst not found.")
                            .with_next("end_workflow")
                    )
            })
        )
        .step(
            Step::switch("check_condition")
                .with_condition("${int(table_metadata_origin.lastModifiedTime) > int(table_metadata_snapshot.lastModifiedTime)}", "decide_sql_file")
                .with_next("write_success_no_diff")
        )
        .step(
            Step::switch("decide_sql_file")
                .with_switch_case(SwitchCase {
                    condition: "${import_type == \"action+\"}".to_string(),
                    next: None,
                    steps: None,
                    body: Some(Box::new(workflows_rs::StepBody::Assign {
                        assigns: vec![("sql_filename".to_string(), "diff_action_plus.sql".into())],
                        next: None,
                    }))
                })
                .with_switch_case(SwitchCase {
                    condition: "${import_type != \"action+\"}".to_string(),
                    next: None,
                    steps: None,
                    body: Some(Box::new(workflows_rs::StepBody::Assign {
                        assigns: vec![("sql_filename".to_string(), "diff_file.sql".into())],
                        next: None,
                    }))
                })
                .with_next("read_sql_file")
        )
        .step(
            Step::call("read_sql_file", "googleapis.storage.v1.objects.get")
                .with_arg("bucket", "${sys.get_env(\"DIFF_QUERY_BUCKET\")}")
                .with_arg("object", "${sql_filename}")
                .with_arg("alt", "media")
                .with_result("sql_content")
        )
        .step(
            Step::assign("build_query", vec![
                ("decoded_content".to_string(), "${text.decode(sql_content, \"UTF-8\")}".into()),
                ("snapshot".to_string(), "${snapshot_project + \".\" + snapshot_dataset + \".\" + snapshot_table}".into()),
                ("query_replaced_snapshot".to_string(), "${text.replace_all(decoded_content,\"${snapshot}\", snapshot)}".into()),
                ("build_query".to_string(), "${
                       text.replace_all(text.replace_all(text.replace_all(query_replaced_snapshot,
                        \"${origin}\", snapshot_project + \".\" + snapshot_dataset + \".item_mst\"),
                        \"${export_uri}\", \"gs://\" + bucket + \"/diffdata/\" + token + \"/*.jsonl.gz\"),
                        \"${dataset}\", snapshot_project + \".\" + snapshot_dataset)
                     }".into())
            ]).with_next("check-filter")
        )
        .step(
            Step::switch("check-filter")
                .with_condition("${filters == null}", "delete-item-filter")
                .with_next("add-filter")
        )
        .step(
            Step::assign("delete-item-filter", vec![
                ("build_query".to_string(), "${text.replace_all(build_query, \"${item_filter}\", \"\")}".into())
            ]).with_next("diff-data")
        )
        .step(
            Step::assign("add-filter", vec![
                ("build_query".to_string(), "${text.replace_all(build_query, \"${item_filter}\", filters)}".into())
            ]).with_next("diff-data")
        )
        .step(
             Step::try_step(
                "diff-data",
                Steps::new().step(
                    Step::call("insert_job", "googleapis.bigquery.v2.jobs.insert")
                        .with_arg("projectId", "${project_id}")
                        .with_arg("body", serde_yaml::from_str::<serde_yaml::Value>(r#"
                            configuration:
                                query:
                                    query: ${build_query}
                                    allowLargeResults: true
                                    useLegacySql: false
                                    queryParameters: ${query_params}
                        "#).unwrap())
                )
            )
            .with_retry("${retry_predicate}")
            .with_except(Except {
                r#as: "e".to_string(),
                steps: Steps::new()
                    .step(
                        Step::call("write_query_error_log", "handle_system_error")
                            .with_arg("id", "${id}")
                            .with_arg("message", "import failed because of query error.")
                            .with_next("end_workflow")
                    )
            })
        )
        .step(
            Step::call("counter_rows", "check_diff_snapshot")
                .with_arg("snapshot", "${snapshot}")
                .with_arg("projectId", "${project_id}")
                .with_result("counter_rows")
        )
        .step(
            Step::switch("switch_has_any_rows")
                .with_condition("${int(counter_rows) == 0}", "write_success_no_diff")
        )
        .step(
            Step::try_step(
                "run-item-mst-import-job",
                Steps::new().step(
                    Step::call("run_import_job", "googleapis.run.v2.projects.locations.jobs.run")
                        .with_arg("name", "${ \"projects/\" + project_id + \"/locations/asia-northeast1/jobs/item-mst-import-job\" }")
                        .with_arg("body", serde_yaml::from_str::<serde_yaml::Value>(r#"
                            overrides:
                                containerOverrides:
                                    args:
                                        - ${site_id}
                                        - ${bucket}
                                        - ${"diffdata/" + token}
                                        - ${sys.get_env("GOOGLE_CLOUD_WORKFLOW_EXECUTION_ID")}
                            connector_params:
                                timeout: 7200
                        "#).unwrap())
                        .with_result("runResult")
                )
            ).with_retry("${retry_predicate}")
            .with_except(Except {
                r#as: "e".to_string(),
                steps: Steps::new()
                 .step(
                    Step::call("write_import_error", "handle_system_error")
                        .with_arg("id", "${id}")
                        .with_arg("message", "import failed because of item import error.")
                        .with_next("end_workflow")
                 )
            })
        )
        .step(
            Step::try_step(
                "run-item-embedding-job",
                 Steps::new().step(
                    Step::call("run_embedding_job", "googleapis.run.v2.projects.locations.jobs.run")
                        .with_arg("name", "${ \"projects/\" + project_id + \"/locations/asia-northeast1/jobs/item-embedding-job\" }")
                         .with_arg("body", serde_yaml::from_str::<serde_yaml::Value>(r#"
                            overrides:
                                containerOverrides:
                                    args:
                                        - ${site_id}
                                        - ${sys.get_env("GOOGLE_CLOUD_WORKFLOW_EXECUTION_ID")}
                            connector_params:
                                timeout: 86400
                        "#).unwrap())
                        .with_result("runResult")
                 )
            ).with_next("write_success")
            .with_except(Except {
                r#as: "e".to_string(),
                steps: Steps::new()
                 .step(
                    Step::call("write_embedding_error", "handle_system_error")
                        .with_arg("id", "${id}")
                        .with_arg("message", "import failed because of embedding error.")
                        .with_next("end_workflow")
                 )
            })
        )
        .step(
            Step::call("write_success_no_diff", "import_log_no_diff")
                .with_arg("id", "${id}")
                .with_next("end_workflow")
        )
        .step(
            Step::call("write_success", "import_log_success")
                .with_arg("id", "${id}")
                .with_next("end_workflow")
        );

     wf = wf.step(
         Step::call("end_workflow", "release_lock") 
            .with_arg("site_id", "${site_id}")
            .with_arg("owner", "${owner}")
     ).step(
         Step::return_step("finish_workflow", "Workflow finished.")
     );

     wf = wf.add_subworkflow("import_log_start", Steps::new()
         .params(HashMap::from([
             ("id".to_string(), "id".into()),
             ("site_id".to_string(), "site_id".into()),
             ("import_type".to_string(), "import_type".into()),
             ("file_source_type".to_string(), "file_source_type".into()),
         ]))
         .step(
             Step::try_step("update_log", Steps::new().step(
                 Step::call("update_log_call", "http.post")
                    .with_arg("url", "${sys.get_env(\"UPDATE_LOG_ENDPOINT\")+ \"/log/start\"}")
                    .with_arg("body", serde_yaml::from_str::<serde_yaml::Value>(r#"
                        id: ${id}
                        site_id: ${site_id}
                        source:
                           source_type: ${import_type}
                           file_source_type: ${file_source_type}
                    "#).unwrap())
             ))
             .with_retry("${retry_predicate}")
             .with_except(Except {
                 r#as: "e".to_string(),
                 steps: Steps::new().step(
                     Step::raise_step("unhandled_update_log", "${e}")
                 )
             })
         )
     );

     wf = wf.add_subworkflow("import_log_another_import_in_progress", Steps::new()
         .params(HashMap::from([("id".to_string(), "id".into())]))
         .step(
             Step::call("update_log", "import_log_write_and_forget")
                .with_arg("id", "${id}")
                .with_arg("path", "/log/another_import_in_progress")
         )
     );

     wf = wf.add_subworkflow("import_log_system_error", Steps::new()
         .params(HashMap::from([("id".to_string(), "id".into())]))
         .step(
             Step::call("update_log", "import_log_write_and_forget")
                .with_arg("id", "${id}")
                .with_arg("path", "/log/system_error")
         )
     );

     wf = wf.add_subworkflow("import_log_no_diff", Steps::new()
         .params(HashMap::from([("id".to_string(), "id".into())]))
         .step(
             Step::call("update_log", "import_log_write_and_forget")
                .with_arg("id", "${id}")
                .with_arg("path", "/log/no_diff")
         )
     );

     wf = wf.add_subworkflow("import_log_success", Steps::new()
         .params(HashMap::from([("id".to_string(), "id".into())]))
         .step(
             Step::call("update_log", "import_log_write_and_forget")
                .with_arg("id", "${id}")
                .with_arg("path", "/log/success")
         )
     );

     wf = wf.add_subworkflow("import_log_write_and_forget", Steps::new()
         .params(HashMap::from([
             ("id".to_string(), "id".into()),
             ("path".to_string(), "path".into()),
         ]))
         .step(
             Step::try_step("update_log", Steps::new().step(
                 Step::call("update_log_call", "http.post")
                    .with_arg("url", "${sys.get_env(\"UPDATE_LOG_ENDPOINT\")+ path}")
                    .with_arg("body", serde_yaml::from_str::<serde_yaml::Value>(r#"
                        id: ${id}
                    "#).unwrap())
             ))
             .with_retry("${retry_predicate}")
             .with_except(Except{
                 r#as: "e".to_string(),
                 steps: Steps::new().step(
                     Step::call("log_error_message_for_system_error", "sys.log")
                        .with_arg("data", "${path + \": \" + e.message}")
                        .with_arg("severity", "ERROR")
                 )
             })
         )
     );

     wf = wf.add_subworkflow("handle_system_error", Steps::new()
         .params(HashMap::from([
             ("id".to_string(), "id".into()),
             ("message".to_string(), "message".into()),
         ]))
         .step(
             Step::call("log_error_message", "sys.log")
                .with_arg("data", "${message}")
                .with_arg("severity", "ERROR")
         )
         .step(
             Step::call("write_system_error_for_origin_error_log", "import_log_system_error")
                .with_arg("id", "${id}")
         )
     );

     wf = wf.add_subworkflow("acquire_lock", Steps::new()
         .params(HashMap::from([
             ("site_id".to_string(), "site_id".into()),
             ("owner".to_string(), "owner".into()),
         ]))
         .step(
             Step::try_step("try_acquire_lock", Steps::new().step(
                 Step::call("acquire_lock_call", "http.post")
                    .with_arg("url", "${sys.get_env(\"UPDATE_LOG_ENDPOINT\")+ \"/lock\"}")
                    .with_arg("body", serde_yaml::from_str::<serde_yaml::Value>(r#"
                        site_id: ${site_id}
                        owner: ${owner}
                    "#).unwrap())
                    .with_result("ACQ_LOCK_RESULT")
             ))
             .with_retry("${retry_predicate_for_acquire_lock}")
             .with_except(Except {
                 r#as: "e".to_string(),
                 steps: Steps::new().step(
                     Step::raise_step("raise_error", "${e}")
                 )
             })
         )
     );

     wf = wf.add_subworkflow("release_lock", Steps::new()
         .params(HashMap::from([
             ("site_id".to_string(), "site_id".into()),
             ("owner".to_string(), "owner".into()),
         ]))
         .step(
             Step::try_step("try_acquire_lock", Steps::new().step(
                 Step::call("release_lock_call", "http.delete")
                    .with_arg("url", "${sys.get_env(\"UPDATE_LOG_ENDPOINT\")+ \"/lock\"}")
                    .with_arg("body", serde_yaml::from_str::<serde_yaml::Value>(r#"
                        site_id: ${site_id}
                        owner: ${owner}
                    "#).unwrap())
             ))
             .with_retry("${retry_predicate}")
             .with_except(Except {
                 r#as: "e".to_string(),
                 steps: Steps::new().step(
                     Step::raise_step("release_lock_unhandled_errors", "${e}")
                 )
             })
         )
     );

     wf = wf.add_subworkflow("retry_predicate", Steps::new()
         .params(HashMap::from([("e".to_string(), "e".into())]))
         .step(
             Step::call("log_error_message", "sys.log")
                .with_arg("data", "${e.message}")
                .with_arg("severity", "INFO")
         )
         .step(
             Step::return_step("what_to_repeat", true)
         )
     );
     
     wf = wf.add_subworkflow("retry_predicate_for_acquire_lock", Steps::new()
         .params(HashMap::from([("e".to_string(), "e".into())]))
         .step(
             Step::call("log_error_message", "sys.log")
                .with_arg("data", "${e.message}")
                .with_arg("severity", "INFO")
         )
         .step(
             Step::switch("do_not_repeat_for_locked")
                .with_switch_case(SwitchCase {
                    condition: "${e.code == 409}".to_string(),
                    next: None,
                    steps: None,
                    body: Some(Box::new(workflows_rs::StepBody::Return {
                        r#return: serde_yaml::Value::Bool(false)
                    }))
                })
         )
         .step(
             Step::return_step("do_repeat", true)
         )
     );

     wf = wf.add_subworkflow("check_diff_snapshot", Steps::new()
         .params(HashMap::from([
             ("snapshot".to_string(), "snapshot".into()),
             ("projectId".to_string(), "projectId".into()),
         ]))
         .step(
             Step::call("call_bigquery", "googleapis.bigquery.v2.jobs.query")
                .with_arg("projectId", "${projectId}")
                .with_arg("body", serde_yaml::from_str::<serde_yaml::Value>(r#"
                    query: ${"SELECT COUNT(1) AS cnt FROM `" + snapshot + "` WHERE mode != 'nop'"}
                    useLegacySql: false
                "#).unwrap())
                .with_result("query_result")
         )
         .step(
             Step::return_step("return_result", "${query_result.rows[0].f[0].v}")
         )
     );

    let yaml_str = wf.to_yaml();
    println!("{}", yaml_str);
    let mut file = File::create("workflow.yaml")?;
    file.write_all(yaml_str.as_bytes())?;

    Ok(())
}
