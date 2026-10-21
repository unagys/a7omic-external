fn main() {

    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if args.len() == 2 && args[0] == "--dll-check" {

        match a7omic_internal::check_runtime(std::path::Path::new(&args[1])) {

            Ok(report) => match serde_json::to_string(&report) {

                Ok(report) => println!("{report}"),
                Err(error) => {

                    eprintln!("Failed to serialize DLL check: {error}");
                    std::process::exit(1);

                }

            },
            Err(error) => {

                eprintln!("DLL check failed: {error}");
                std::process::exit(1);

            }

        }
        return;

    }
    if args.len() == 1 && args[0] == "--status" {

        match serde_json::to_string(&a7omic_internal::internal_status()) {

            Ok(status) => println!("{status}"),
            Err(error) => {

                eprintln!("Failed to serialize backend status: {error}");
                std::process::exit(1);

            }

        }
        return;

    }

    if !args.is_empty() {

        eprintln!("Usage: a7omic_internal [--status | --dll-check <path>]");
        std::process::exit(2);

    }

    if let Err(error) = a7omic_internal::run() {

        eprintln!("Internal backend failed: {error}");
        std::process::exit(1);

    }

}
