// Define the entry point - Purpose: Run the command and exit with its code
fn main() {
    // Silence the crash text of an internal fault - Purpose: A crash message could quote data
    std::panic::set_hook(Box::new(|_| eprintln!("error: internal fault")));
    // Collect the arguments, tolerating bytes that are not text - Purpose: Never crash on them
    let arguments: Vec<String> = std::env::args_os().map(|a| a.to_string_lossy().into_owned()).collect();
    // Run and catch any fault - Purpose: Exit four instead of an abort
    let code = std::panic::catch_unwind(|| {
        // Run with the real storage and streams - Purpose: The program
        proxy_feature_scan::command_line::command_line_run(&arguments, &proxy_feature_scan::location::DefaultStorage, &mut std::io::stdout(), &mut std::io::stderr())
    })
    // Map a fault to four - Purpose: The documented internal error code
    .unwrap_or(4);
    // Leave with the code - Purpose: The gate answer
    std::process::exit(code);
}
