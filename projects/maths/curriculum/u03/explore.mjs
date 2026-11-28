import { connect } from "./mcp.mjs";
const c = await connect();
const h = await c.call("help", { topic: "cas" });
console.log(JSON.stringify(h.data?.schema?.properties ?? h).slice(0, 1500));
console.log(JSON.stringify(await c.call("cas", { op: "derivative", expr: "x^2+2*y^2", var: "y" })));
c.close();
