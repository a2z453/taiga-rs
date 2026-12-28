import {getChatGPTUser,chatGPTSignInPath,chatGPTSignOutPath} from "../chatgpt-auth";
import {getDb} from "@/db";
import {profiles} from "@/db/schema";
import {eq} from "drizzle-orm";
import Manager from "./Manager";
export const dynamic="force-dynamic";
export default async function Manage(){
 const u=await getChatGPTUser();
 if(!u)return <main className="intro"><div className="eyebrow">Profile sharing</div><h1>Give your favorites a home.</h1><p>Sign in to publish, update or remove your profile. Visitors can open your link without signing in.</p><a className="btn" href={chatGPTSignInPath("/manage")} target="_top">Sign in with ChatGPT</a></main>;
 const [row]=await getDb().select({slug:profiles.slug,content:profiles.content}).from(profiles).where(eq(profiles.owner,u.userId)).limit(1);
 return <main><div className="row"><h1>Your profile</h1><a href={chatGPTSignOutPath("/")} target="_top">Sign out</a></div><Manager current={row??null}/></main>
}
