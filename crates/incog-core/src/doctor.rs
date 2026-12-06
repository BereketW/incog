pub use incog_sandbox::doctor::{Check, CheckStatus, DoctorReport};

pub fn run_doctor() -> DoctorReport {
    DoctorReport::run()
}

pub fn print_doctor(report: &DoctorReport) {
    for check in &report.checks {
        let mark = match check.status {
            CheckStatus::Ok => "ok",
            CheckStatus::Warn => "warn",
            CheckStatus::Fail => "fail",
        };
        println!("{mark:4}  {} — {}", check.name, check.detail);
    }
}
