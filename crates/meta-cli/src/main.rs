//! `prism-meta-dev [--port 4327] [--ui app/ui/dist] [--data <folder>]` runs the command layer over HTTP on this computer
//! only, so the interface can be tried and tested in a browser. It isn't part of the installed program.

mod serve;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Err(e) = serve::serve(&args) {
        eprintln!("prism-meta-dev: {e}");
        std::process::exit(1);
    }
}
