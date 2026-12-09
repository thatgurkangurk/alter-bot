pub mod sanitise {
    #[must_use]
    pub fn sanitise_pings(input: &str) -> String {
        input
            .replace("@everyone", "@\u{200B}everyone")
            .replace("@here", "@\u{200B}here")
            .replace("<@", "<\u{200B}@")
    }
}
