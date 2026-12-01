use std::process::Command;

pub(crate) fn docker<S: AsRef<std::ffi::OsStr>>(args: &[S]) -> String {
    let output = Command::new("docker")
        .args(args)
        .output()
        .expect("运行 Docker");
    assert!(
        output.status.success(),
        "docker {:?}：{}",
        args.iter().map(|arg| arg.as_ref()).collect::<Vec<_>>(),
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap()
}
