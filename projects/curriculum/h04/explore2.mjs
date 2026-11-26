import { connect } from "./mcp.mjs";
const c = await connect();
await c.call("toolsets_enable",{names:["object","style","number","shape","text","layout","group","anim","timeline","graph","math","lesson","output"]});
for (const n of ["shape_rect","graph_point_on","graph_vline"]) { const h=await c.call("help",{topic:n}); const p=h.data.schema.properties; console.log(n, Object.entries(p).filter(([k])=>!["id","label","style","group","reveal"].includes(k)).map(([k,v])=>k+":"+JSON.stringify(v.description||v.type).slice(0,90)).join("\n  ")); }
c.close();
