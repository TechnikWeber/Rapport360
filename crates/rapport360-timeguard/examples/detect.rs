//! Prints the detected time service and the fix steps Rapport360 would offer.
//! `cargo run -p rapport360-timeguard --example detect`

fn main() {
    let service = rapport360_timeguard::detect_service();
    println!("service: {service:?}");
    for step in rapport360_timeguard::fix_steps(service) {
        println!("step {}: {} {:?}", step.id, step.program, step.args);
    }
}
