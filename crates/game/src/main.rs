//! The program for PCs. Everything is in the library beside it, because Android
//! loads an app as a library.

fn main() -> Result<(), platform::Error> {
    game::run()
}
