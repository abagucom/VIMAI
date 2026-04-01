pub fn execute_pipeline_with_env(
    pipeline: &[String],
    initial_arg: Option<String>,
    envs: &HashMap<String, String>,
    cwd: Option<&Path>,
) -> Result<String, String> {
    let mut last_stdout: Option<Vec<u8>> = None;

    for (i, cmd_str) in pipeline.iter().enumerate() {
        let mut cmd_to_run = cmd_str.clone();
        for (k, v) in envs {
            cmd_to_run = cmd_to_run.replace(&format!("${}", k), v);
        }

        let parts =
            shell_words::split(&cmd_to_run).map_err(|e: shell_words::ParseError| e.to_string())?;
        let mut cmd = Command::new(&parts[0]);
        cmd.args(&parts[1..]);
        if let Some(path) = cwd {
            cmd.current_dir(path);
        }

        if i == 0 {
            if let Some(arg) = &initial_arg {
                cmd.arg(arg);
            }
        }

        if let Some(input) = last_stdout {
            cmd.stdin(std::process::Stdio::piped());
            cmd.stdout(std::process::Stdio::piped());
            let mut child = cmd.spawn().map_err(|e: std::io::Error| e.to_string())?;

            use std::io::Write;
            if let Some(mut stdin) = child.stdin.take() {
                stdin
                    .write_all(&input)
                    .map_err(|e: std::io::Error| e.to_string())?;
            }

            let output = child
                .wait_with_output()
                .map_err(|e: std::io::Error| e.to_string())?;
            last_stdout = Some(output.stdout);
        } else {
            cmd.stdout(std::process::Stdio::piped());
            let output = cmd.output().map_err(|e: std::io::Error| e.to_string())?;
            last_stdout = Some(output.stdout);
        }
    }

    Ok(String::from_utf8_lossy(&last_stdout.unwrap_or_default()).to_string())
}
