import {getChatGPTUser} from "../../chatgpt-auth";
import {getDb} from "@/db";
import {profiles} from "@/db/schema";
import {eq} from "drizzle-orm";
import {readProfile} from "../../model";
export const dynamic="force-dynamic";
async function change(req:Request){
 const u=await getChatGPTUser();
 if(!u)return new Response("Sign in to manage a profile.",{status:401});
 if(req.headers.get("origin")!==new URL(req.url).origin||req.headers.get("x-taigars")!=="profile")return new Response("Invalid origin.",{status:403});
 const db=getDb();
 if(req.method==="DELETE"){
   await db.delete(profiles).where(eq(profiles.owner,u.userId));
   return Response.json({slug:null});
 }
 if(!req.headers.get("content-type")?.startsWith("application/json")||Number(req.headers.get("content-length")??Infinity)>128000)
   return new Response("Expected a profile under 128 KB.",{status:413});
 let content:string;
 try{content=JSON.stringify(readProfile(await req.json()));}
 catch{return new Response("Invalid profile file.",{status:400});}
 const updated=new Date().toISOString();
 const [row]=await db.insert(profiles).values({owner:u.userId,slug:crypto.randomUUID(),content,updated})
 .onConflictDoUpdate({target:profiles.owner,set:{content,updated}}).returning({slug:profiles.slug});
 return Response.json(row);
}
export const POST=change;
export const DELETE=change;
