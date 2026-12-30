import {test} from 'node:test';
import assert from 'node:assert/strict';
import {createServer} from 'node:http';
import {spawn} from 'node:child_process';
import {once} from 'node:events';
import {resolve} from 'node:path';
const rust=process.env.TEST_RUST==='1';
const exec=rust?resolve(process.env.RUST_BINARY||'backend-rust/target/debug/kimodo-server'):process.execPath;
const listen=async s=>{s.listen(0,'127.0.0.1');await once(s,'listening');return s.address().port};
const close=s=>new Promise(r=>s.close(r));
const freePort=async()=>{const s=createServer();const p=await listen(s);await close(s);return p};
const post=body=>({method:'POST',headers:{'Content-Type':'application/json'},body:JSON.stringify(body)});
async function start(port,env){
 const child=spawn(exec,rust?[]:['server.js'],{env:{...process.env,PORT:String(port),QWEN_BASE_URL:'',QWEN_VISION_BASE_URL:'',QWEN_VISION_MODEL:'',KIMODO_BASE_URL:'',LOCAL_QWEN_BRIDGE_URL:'',ENABLE_LOCAL_QWEN:'0',...env},stdio:['ignore','pipe','pipe']});
 let logs='';child.stdout.on('data',d=>logs+=d);child.stderr.on('data',d=>logs+=d);child.on('error',e=>logs+=e.message);
 try{for(let i=0;i<100;i++){if(logs.includes('Kimodo Motion Studio'))return child;if(child.exitCode!==null)break;await new Promise(r=>setTimeout(r,50))}throw Error('Startup failed: '+logs)}catch(e){child.kill();throw e}
}
const stop=async child=>{if(child.exitCode===null&&child.signalCode===null){const exit=once(child,'exit');child.kill();await exit}};
test('backend parity: routes, assets, vision transform, secrets and offline guards',async()=>{
 let calls=[];const mock=createServer(async(req,res)=>{let raw='';for await(const c of req)raw+=c;calls.push({path:req.url,method:req.method,body:raw?JSON.parse(raw):null,auth:req.headers.authorization});res.setHeader('Content-Type','application/json');res.end(JSON.stringify({ok:true,choices:[{message:{content:'pose'}}]}))});const mp=await listen(mock);const port=await freePort();const url=`http://127.0.0.1:${port}`;let child;
 try{child=await start(port,{QWEN_BASE_URL:`http://127.0.0.1:${mp}/v1`,QWEN_API_KEY:'chat-secret',QWEN_VISION_MODEL:'mock-vl',QWEN_VISION_API_KEY:'vision-secret',KIMODO_BASE_URL:`http://127.0.0.1:${mp}`,KIMODO_API_KEY:'motion-secret',...(rust?{LOCAL_QWEN_BRIDGE_URL:`http://127.0.0.1:${mp}`}: {})});
 const cfg=await (await fetch(url+'/api/config')).json();assert.equal(cfg.visionModel,'mock-vl');assert.equal(cfg.qwen,true);assert.equal(cfg.runtime,true);assert.ok(!JSON.stringify(cfg).includes('secret'));if(rust)assert.equal(cfg.backend,'rust');
 for(const file of ['/','/style.css','/src/app.js','/runtime/model_math.js','/src/collapse_vertical_icon.svg'])assert.equal((await fetch(url+file)).status,200,file);
 for(const file of ['/server.js','/backend-rust/Cargo.toml','/api/unknown'])assert.equal((await fetch(url+file)).status,404,file);
 const routes=[['/api/qwen/chat','/v1/chat/completions','chat-secret'],['/api/qwen/embed','/v1/embeddings','chat-secret'],...['encode','motion','constrained-motion','tokenize','teacher','train','evaluate'].map(p=>['/api/runtime/'+p,'/'+p,'motion-secret'])];
 for(const [path,upstream,key] of routes){const body={hello:path};assert.equal((await fetch(url+path,post(body))).status,200,path);assert.deepEqual(calls.at(-1),{path:upstream,method:'POST',body,auth:'Bearer '+key})}
 assert.equal((await fetch(url+'/api/runtime/status')).status,200);assert.equal(calls.at(-1).method,'GET');
 assert.equal((await fetch(url+'/api/qwen/vision',post({text:'pose',images:['data:image/png;base64,aGVsbG8=']}))).status,200);assert.equal(calls.at(-1).body.model,'mock-vl');assert.equal(calls.at(-1).auth,'Bearer vision-secret');assert.equal(calls.at(-1).body.messages[0].content[1].type,'image_url');
 assert.ok((await fetch(url+'/api/qwen/vision',post({text:'pose',images:['https://example.com/x']}))).status>=400);
 if(rust){assert.equal((await fetch(url+'/api/local/qwen',post({text:'hello'}))).status,200);assert.equal(calls.at(-1).path,'/api/local/qwen');assert.equal((await fetch(url+'/api/health')).status,200);assert.equal((await fetch(url+'/api/qwen/chat',{...post({}),headers:{...post({}).headers,Origin:'https://example.com'}})).status,403);assert.equal((await fetch(url+'/api/qwen/chat',{method:'POST',headers:{'Content-Type':'application/json'},body:'{'})).status,400);assert.equal((await fetch(url+'/src/app.js',{method:'HEAD'})).status,200);}
 else assert.equal((await fetch(url+'/api/local/qwen',post({text:'hello'}))).status,503);
 }finally{if(child)await stop(child);await close(mock)}
 let offline;try{offline=await start(port,{});assert.equal((await fetch(url+'/api/runtime/motion',post({}))).status,503);assert.equal((await fetch(url+'/api/local/qwen',post({text:'hi'}))).status,503)}finally{if(offline)await stop(offline)}
});
