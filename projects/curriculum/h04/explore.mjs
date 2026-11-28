import { connect } from "./mcp.mjs";
const c = await connect();
const p = await c.request("prompts/get",{name:"make_lesson",arguments:{topic:"Optimisation with derivatives: box from a sheet, max volume where V'=0",length:"45",audience:"senior high school"}});
console.log(JSON.stringify(p).slice(0,6000));
for (const u of ["prayog://catalog","prayog://style-guide"]) { const r=await c.request("resources/read",{uri:u}); console.log("=====",u); console.log(r.contents.map(x=>x.text).join("\n").slice(0,9000)); }
c.close();
