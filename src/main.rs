mod adapters;
mod hexagon;
mod hosts;

fn main() -> std::process::ExitCode {
    hosts::cli::main()
}
