import { connect } from "../../taylor/mcp.mjs";
const c = await connect();
try {
  await c.call("toolsets_enable", { names: ["object","style","number","shape","text","layout","group","anim","timeline","graph","math","lesson","output"] });
  for (const t of ["layout_number_line","shape_arc","timeline_beat","text_math"]) console.log("=====",t,"\n",JSON.stringify(await c.call("help",{topic:t})).slice(0,2500));
} catch (e) { console.error(e.message); }
c.close();
