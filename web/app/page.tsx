export default function Home(){
 return <main>
 <section className="hero" id="download">
 <div><div className="eyebrow">Windows x64   /   Public beta</div>
 <h1>Your next<br/>episode<br/><em>is waiting.</em></h1>
 <p>Pick up where you left off, check the next airing time and keep your anime list in sync with AniList.</p>
 <a className="btn" href="https://github.com/a2z453/taiga-rs/releases/latest/download/TaigaRS-Windows-x64.zip">Download for Windows</a>
 <small>Version 2.0.0 · ZIP · Unsigned beta · <a href="https://github.com/a2z453/taiga-rs">GitHub source</a></small></div>
 <div className="art" aria-label="Illustrated sample anime profile">
 <div className="sample"><div className="sky"><div className="sun"/><div className="hills"/><div className="city">{Array.from({length:26},(_,i)=><i key={i} style={{height:(18+(i*37)%67)+"%"}}/>)}</div></div><div className="person"><b>R</b><h2>Rin</h2><small>Sample profile</small></div>
 <div className="tiles">{[["128","Titles"],["2,146","Episodes"],["6","Favorites"]].map(([n,t])=><div key={t}><strong>{n}</strong>{t}</div>)}</div>
 <div className="tags"><span>Fantasy</span><span>Slice of life</span><span>Adventure</span></div></div></div>
 </section>
 <section className="guide"><div><div className="eyebrow">Get started</div><h2>From ZIP to watchlist</h2><p>Extract the whole ZIP. Keep the runtime DLL next to TaigaRS.exe and launch the app. The first library is a sample.</p><p>Open Settings › Services, enter your AniList username and choose Synchronize now. A public list needs no token.</p><p>Already use Hayase? Select it beside Continue watching. Choose the episode in Hayase and update your progress in TaigaRS.</p></div>
 <div><div className="eyebrow">Share your taste</div><h2>Follow your friends</h2><p>In Profile, edit your visitor visibility and save. Choose Share profile › Export for web. Review the snapshot in your browser before publishing it. Share the link, follow other profiles and post updates to your feed.</p><a className="btn alt" href="/manage">Manage my profile</a></div></section>
 <section id="privacy"><h2>Privacy</h2><p>The Windows app keeps your library and settings on your computer. It requests artwork, metadata and schedules from external services. Optional sync, playback, Discord and webhook features share data with the services you choose.</p><p>Web profiles are optional. Sign in with ChatGPT to publish a snapshot. We store your site-specific account ID, the selected profile data, a random link ID and the date of the update. Following stores a connection to that profile. Updates you post are public. Unfollow from Following, or delete your own updates there. Unpublishing removes the profile, its posts and incoming follows. Anyone with the link can read and copy the snapshot. The app never uploads your full library backup.</p><p>Local privacy changes do not update your web profile. Use <a href="/manage">Manage profile</a> to replace or remove it. Removing a profile disables the link but cannot recall copies made by others. Artwork is requested from AniList.</p></section>
 </main>
}
