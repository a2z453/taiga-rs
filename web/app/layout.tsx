import "./globals.css";
export const metadata={title:"TaigaRS • Anime tracker for Windows",description:"Pick up your next episode, track your library and share a profile on your terms.",icons:{icon:"/favicon.svg"}};
export default function Layout({children}:{children:React.ReactNode}){
 return <html lang="en"><body><header><a className="brand" href="/"><img width="38" height="38" alt="" src="/favicon.svg"/>Taiga<span>RS</span></a><nav><a href="/feed">Following</a><a href="/manage">My profile</a><a href="/#download">Download</a></nav></header>{children}<footer><span>TaigaRS by <a href="https://github.com/a2z453">a2z453</a></span><a href="https://github.com/a2z453/taiga-rs/tree/main/web">Source · AGPLv3</a> <a href="/#privacy">Privacy</a><a href="/manage">Manage profile</a></footer></body></html>
}
