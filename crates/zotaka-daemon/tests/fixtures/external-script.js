document.title = "External Script Loaded";
const heading = document.querySelector("h1");
heading.textContent = "Heading from external script";
heading.setAttribute("data-loaded", "yes");
