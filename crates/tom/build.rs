//! Gives the program for Windows its icon, and the name that the Task Manager shows.

fn main() {
    #[cfg(windows)]
    {
        let mut resource = winresource::WindowsResource::new();
        resource.set_icon("../../Resources/Tom.ico");
        resource.set("ProductName", "Tom").set("FileDescription", "Tom").set("CompanyName", "The Dev Labs");
        resource.compile().expect("the Windows SDK can read the icon");
    }
}
