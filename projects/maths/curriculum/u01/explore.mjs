import { connect } from "./mcp.mjs";
const c = await connect();
const cat = await c.request("resources/read", { uri: "prayog://catalog" });
console.log(cat.contents[0].text);
const sg = await c.request("resources/read", { uri: "prayog://style-guide" });
console.log(sg.contents[0].text);
c.close();
