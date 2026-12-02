//! Rowser's bounded, experimental JavaScript subset. No OS, network or storage APIs.
// Unsupported syntax rejects the entire script before committing DOM changes.
use super::Dom;
#[path="json.rs"]
mod json;
#[path="js_lex.rs"]
mod js_lex;
use std::sync::Arc;
use std::time::{Instant,Duration};
use std::collections::{HashMap,VecDeque};
#[path="gc.rs"]
mod gc;
#[path="async_js.rs"]
mod async_js;
#[path="fetch_policy.rs"]
pub mod fetch_policy;
#[path="storage.rs"]
pub mod storage;
pub use fetch_policy::{FetchRequest,FetchResponse,FetchMethod};
use async_js::{AsyncFrame,AwaitDestination};
#[derive(Clone,Debug,PartialEq)]
enum Token{Id(String),Str(String),Num(f64),P(char),Op(String),End}
type R<T>=Result<T,String>;
fn lex(s:&str)->R<Vec<Token>>{
    if s.len()>32768{return Err("script too large".into())}
    let mut it=s.chars().peekable();let mut out=Vec::new();
    while let Some(c)=it.next(){
        if c.is_whitespace()||c=='\u{feff}'{continue}
        if c=='/'&&it.peek()==Some(&'/'){while let Some(v)=it.next(){if v=='\n'{break}}continue}
        if c=='/'&&it.peek()==Some(&'*'){it.next();let mut closed=false;while let Some(v)=it.next(){if v=='*'&&it.peek()==Some(&'/'){it.next();closed=true;break}}if !closed{return Err("unclosed comment".into())}continue}
        let t=if c=='\''||c=='"'{Token::Str(js_lex::string(&mut it,c)?)
        }else if c.is_ascii_digit()||c=='.'&&it.peek().is_some_and(|x|x.is_ascii_digit()){js_lex::number(&mut it,c)?
        }else if c.is_alphabetic()||c=='_'||c=='$'{let mut id=c.to_string();while it.peek().is_some_and(|x|x.is_alphanumeric()||*x=='_'||*x=='$'){id.push(it.next().unwrap());}Token::Id(id)
        }else if matches!(c,'&'|'|'|'?')&&it.peek()==Some(&c){it.next();Token::Op(format!("{c}{c}"))}
        else if matches!(c,'<'|'>')&&it.peek()==Some(&c){
            it.next();let mut op=format!("{c}{c}");
            if c=='>'&&it.peek()==Some(&'>'){it.next();op.push('>');}
            if it.peek()==Some(&'='){it.next();op.push('=');}Token::Op(op)
        }
        else if matches!(c,'&'|'|'|'^'){
            let mut op=c.to_string();if it.peek()==Some(&'='){it.next();op.push('=');}Token::Op(op)
        }
        else if matches!(c,'+'|'-'|'*'|'/'|'%')&&it.peek()==Some(&'='){it.next();Token::Op(format!("{c}="))}
        else if c=='='&&it.peek()==Some(&'>'){it.next();Token::Op("=>".into())}
        else if matches!(c,'='|'!'|'<'|'>'){
            if it.peek()==Some(&'='){it.next();let mut op=format!("{c}=");if matches!(c,'='|'!')&&it.peek()==Some(&'='){it.next();op.push('=');}Token::Op(op)}
            else if c=='='||c=='!'{Token::P(c)}else{Token::Op(c.to_string())}
        }else if ";.+-*/(),{}[]:%?~".contains(c){Token::P(c)}else{return Err(format!("unsupported character U+{:04X} after {} tokens",c as u32,out.len()))};
        out.push(t);if out.len()>4096{return Err("token limit".into())}
    }
    out.push(Token::End);Ok(out)
}
#[derive(Clone,Debug,PartialEq)]
enum Val{Text(String),Num(f64),Bool(bool),Node(usize),Array(usize),Object(usize),Promise(usize),Response(usize),Headers(usize),Storage(bool),Function(String),Null,Undefined}
impl Val{
    fn text(&self)->String{match self{Self::Text(v)=>v.clone(),Self::Num(v)=>v.to_string(),Self::Bool(v)=>v.to_string(),Self::Node(_)=>"[object Element]".into(),Self::Array(_)=>"[object Array]".into(),Self::Object(_)=>"[object Object]".into(),Self::Promise(_)=>"[object Promise]".into(),Self::Response(_)=>"[object Response]".into(),Self::Headers(_)=>"[object Headers]".into(),Self::Storage(_)=>"[object Storage]".into(),Self::Function(_)=>"function () { [Rowser code] }".into(),Self::Null=>"null".into(),Self::Undefined=>"undefined".into()}}
    fn truth(&self)->bool{match self{Self::Null|Self::Undefined=>false,Self::Bool(b)=>*b,Self::Num(n)=>*n!=0.&&!n.is_nan(),Self::Text(t)=>!t.is_empty(),_=>true}}
    fn type_name(&self)->&'static str{match self{Self::Undefined=>"undefined",Self::Num(_)=>"number",Self::Bool(_)=>"boolean",Self::Text(_)=>"string",Self::Function(_)=>"function",_=>"object"}}
    fn number(&self)->R<f64>{match self{Self::Num(v)=>Ok(*v),Self::Bool(v)=>Ok(if *v{1.}else{0.}),Self::Null=>Ok(0.),Self::Undefined=>Ok(f64::NAN),Self::Text(v)=>Ok(if v.trim().is_empty(){0.}else{v.trim().parse().unwrap_or(f64::NAN)}),_=>Err("not a number".into())}}
}
#[derive(Clone)]
struct Function{params:Arc<Vec<String>>,body:Arc<Vec<Token>>,environment:Option<usize>,arrow:bool,prototype:Option<usize>,async_fn:bool}
#[derive(Clone)]
struct Environment{vars:HashMap<String,Val>,parent:Option<usize>,captured:bool}
#[derive(Clone)]
enum Reaction{
    Then{target:usize,fulfilled:Option<String>,rejected:Option<String>},
    Finally{target:usize,callback:String},
    Preserve{target:usize,original:Result<Val,Val>},
    Aggregate{target:usize,index:usize},
    Resume(AsyncFrame)
}
#[derive(Clone,Copy,PartialEq,Eq)]
enum AggregateMode{All,Race,AllSettled}
#[derive(Clone)]
struct Aggregate{mode:AggregateMode,remaining:usize,values:Vec<Option<Val>>}
#[derive(Clone,Default)]
struct PromiseRecord{result:Option<Result<Val,Val>>,waiting:Vec<Reaction>,aggregate:Option<Aggregate>}
#[derive(Clone)]
enum Microtask{Callback(String),Reaction(Reaction,Result<Val,Val>)}
#[derive(Clone)]
struct ResponseRecord{data:Arc<FetchResponse>,used:bool}
#[derive(Clone,Default)]
pub struct Runtime{vars:HashMap<String,Val>,functions:HashMap<String,Function>,fuel:usize,pub executed:usize,pub skipped:usize,pub log:Vec<String>,pub script_errors:Vec<String>,pub last_error:Option<String>,timers:Vec<(Instant,String)>,timer_count:usize,loading:bool,ready_callbacks:Vec<String>,microtasks:VecDeque<Microtask>,promises:HashMap<usize,PromiseRecord>,environments:Vec<Option<Environment>>,arrays:HashMap<usize,Arc<Vec<Val>>>,objects:HashMap<usize,Arc<HashMap<String,Val>>>,next_heap:usize,next_promise:usize,next_callback:usize,fetch_enabled:bool,fetch_count:usize,fetch_queue:Vec<FetchRequest>,fetch_pending:Vec<usize>,responses:Vec<ResponseRecord>,thrown:Option<Val>,prototypes:HashMap<usize,usize>,nonenumerable:HashMap<usize,std::collections::HashSet<String>>,storage_context:Option<storage::Context>,storage_areas:[storage::Area;2]}
#[derive(Clone,Copy,PartialEq,Eq)]
enum Flow{Normal,Break,Continue}
struct Parser<'a>{ts:Arc<Vec<Token>>,pos:usize,dom:&'a mut Dom,vm:&'a mut Runtime,locals:Option<usize>,returned:Option<Val>,depth:usize,loop_depth:usize,flow:Flow,in_function:bool}
impl<'a> Parser<'a>{
    fn tick(&mut self)->R<()>{if self.vm.fuel==0{return Err("execution limit exceeded".into())}self.vm.fuel-=1;Ok(())}
    fn binding(&self,name:&str)->Option<usize>{
        let mut at=self.locals;
        for _ in 0..64{let i=at?;let env=self.vm.environments.get(i)?.as_ref()?;if env.vars.contains_key(name){return Some(i)}at=env.parent;}
        None
    }
    fn lookup(&self,name:&str)->R<Val>{
        if let Some(i)=self.binding(name){return self.vm.environments[i].as_ref().and_then(|e|e.vars.get(name)).cloned().ok_or("invalid binding".into())}
        if name=="this"{return Ok(Val::Undefined)}
        if self.vm.storage_context.is_some()&&matches!(name,"localStorage"|"sessionStorage"){return Ok(Val::Storage(name=="sessionStorage"))}
        self.vm.vars.get(name).cloned().or_else(||self.vm.functions.contains_key(name).then(||Val::Function(name.into()))).ok_or_else(||format!("unknown variable: {name}"))
    }
    fn assign(&mut self,name:String,v:Val,declare:bool)->R<()>{
        let local=if declare{self.locals}else{self.binding(&name)};
        if let Some(i)=local{let env=self.vm.environments[i].as_mut().ok_or("invalid environment")?;if env.vars.len()>=128&&!env.vars.contains_key(&name){return Err("local variable limit".into())}env.vars.insert(name,v);return Ok(())}
        if !declare&&!self.vm.vars.contains_key(&name)&&!self.vm.functions.contains_key(&name){return Err("unknown variable".into())}
        if self.vm.vars.len()>=128&&!self.vm.vars.contains_key(&name){return Err("global variable limit".into())}self.vm.vars.insert(name,v);Ok(())
    }
    fn register_function(&mut self,params:Vec<String>,body:Vec<Token>)->R<String>{
        if self.vm.functions.len()>=64{return Err("function limit".into())}
        let n=self.vm.next_callback;self.vm.next_callback=n.checked_add(1).ok_or("callback ID limit")?;let name=format!("$callback{n}");
        if let Some(i)=self.locals{self.vm.environments[i].as_mut().ok_or("invalid environment")?.captured=true;}
        self.vm.functions.insert(name.clone(),Function{params:Arc::new(params),body:Arc::new(body),environment:self.locals,arrow:false,prototype:None,async_fn:false});Ok(name)
    }
    fn params(&mut self)->R<Vec<String>>{
        self.expect('(')?;let mut params=vec![];
        if !self.eat(')'){loop{if params.len()>=16{return Err("parameter limit".into())}params.push(self.id()?);if self.eat(')'){break}self.expect(',')?;}}
        Ok(params)
    }
    fn arrow_header(&self)->Option<(Vec<String>,usize)>{
        let arrow=Token::Op("=>".into());let mut at=self.pos;
        if let Some(Token::Id(name))=self.ts.get(at){if self.ts.get(at+1)==Some(&arrow){return Some((vec![name.clone()],at+2))}return None}
        if self.ts.get(at)!=Some(&Token::P('(')){return None}at+=1;
        let mut params=vec![];
        if self.ts.get(at)!=Some(&Token::P(')')){loop{
            let Token::Id(name)=self.ts.get(at)? else{return None};
            if params.len()>=16{return None}params.push(name.clone());at+=1;
            if self.ts.get(at)==Some(&Token::P(')')){break}if self.ts.get(at)!=Some(&Token::P(',')){return None}at+=1;
        }}
        at+=1;if self.ts.get(at)==Some(&arrow){Some((params,at+1))}else{None}
    }
    fn arrow_body(&mut self,depth:usize)->R<Vec<Token>>{
        if self.peek()==&Token::P('{'){return self.capture('{','}')}
        let start=self.pos;self.skip_expr(depth+1,0)?;
        let mut body=vec![Token::Id("return".into())];body.extend_from_slice(&self.ts[start..self.pos]);body.push(Token::End);Ok(body)
    }
    fn capture(&mut self,open:char,close:char)->R<Vec<Token>>{
        self.expect(open)?;let mut level=1usize;let start=self.pos;
        while self.peek()!=&Token::End{
            let t=self.next();if t==Token::P(open){level+=1;if level>32{return Err("block nesting limit".into())}}else if t==Token::P(close){level-=1;if level==0{let mut ts=self.ts[start..self.pos-1].to_vec();ts.push(Token::End);return Ok(ts);}}
        }Err("unterminated block".into())
    }
    fn block(&mut self,ts:impl Into<Arc<Vec<Token>>>)->R<()>{
        if self.depth>=20{return Err("execution depth".into())}
        let mut p=Parser{ts:ts.into(),pos:0,dom:&mut *self.dom,vm:&mut *self.vm,locals:self.locals.take(),returned:None,depth:self.depth+1,loop_depth:0,flow:Flow::Normal,in_function:self.in_function};
        p.loop_depth=self.loop_depth;let result=p.program();self.locals=p.locals.take();self.returned=p.returned.take();self.flow=p.flow;result
    }
    fn loop_body(&mut self,body:Arc<Vec<Token>>)->R<Flow>{
        self.loop_depth+=1;let result=self.block(body);self.loop_depth-=1;result?;
        Ok(std::mem::replace(&mut self.flow,Flow::Normal))
    }
    fn for_parts(&mut self)->R<(Vec<Token>,Vec<Token>,Vec<Token>)>{
        let ts=self.capture('(',')')?;let mut parts=vec![vec![]];let mut nesting=0i32;
        for t in ts{if t==Token::End{break}if matches!(t,Token::P('('| '['|'{')){nesting+=1;}if matches!(t,Token::P(')'|']'|'}')){nesting-=1;}
            if t==Token::P(';')&&nesting==0{parts.push(vec![]);}else{parts.last_mut().unwrap().push(t);}}
        if parts.len()!=3{return Err("for header must have three parts".into())}
        for p in &mut parts{p.push(Token::End);}
        let update=parts.pop().unwrap();let test=parts.pop().unwrap();let init=parts.pop().unwrap();Ok((init,test,update))
    }
    fn condition(&mut self,ts:impl Into<Arc<Vec<Token>>>)->R<bool>{
        let mut p=Parser{ts:ts.into(),pos:0,dom:&mut *self.dom,vm:&mut *self.vm,locals:self.locals.take(),returned:None,depth:self.depth+1,loop_depth:0,flow:Flow::Normal,in_function:self.in_function};
        let result=p.expr(0,0).and_then(|v|if p.peek()==&Token::End{Ok(v.truth())}else{Err("invalid condition".into())});
        self.locals=p.locals.take();result
    }
    fn call(&mut self,name:&str,args:Vec<Val>)->R<Val>{
        if let Ok(value)=self.lookup(name){
            if let Val::Function(id)=value{return self.call_function(&id,args)}
            return Err("value is not callable".into())
        }
        self.tick()?;
        if name=="fetch"{
            if !self.vm.fetch_enabled{return Err("Fetch API disabled for this document".into())}
            let request=self.fetch_options(&args)?;
            if self.vm.fetch_count>=4{return Err("document fetch limit".into())}
            let id=self.vm.new_promise()?;
            self.vm.fetch_count+=1;self.vm.fetch_queue.push(FetchRequest{id,..request});self.vm.fetch_pending.push(id);
            return Ok(Val::Promise(id))
        }
        let first=args.first().cloned().unwrap_or(Val::Null);
        match name{"Error"|"TypeError"|"RangeError"=>self.error_value(name,args),"String"=>Ok(Val::Text(first.text())),"Number"=>Ok(Val::Num(first.number().unwrap_or(f64::NAN))),"Boolean"=>Ok(Val::Bool(first.truth())),_=>Err("unknown function".into())}
    }
    fn fetch_options(&self,args:&[Val])->R<FetchRequest>{
        let Some(Val::Text(target))=args.first()else{return Err("fetch requires URL string".into())};
        if args.len()>2||target.is_empty()||target.len()>8192||target.chars().any(char::is_control){return Err("invalid fetch arguments".into())}
        let mut request=FetchRequest{target:target.clone(),..Default::default()};
        let Some(options)=args.get(1)else{return Ok(request)};
        if matches!(options,Val::Undefined|Val::Null){return Ok(request)}
        let Val::Object(id)=options else{return Err("Fetch options must be object".into())};
        // Do not walk inherited properties or accept arbitrary header names.
        for (name,value) in self.vm.object(*id)?{
            match (name.as_str(),value){
                ("method",Val::Text(method))=>request.method=match method.to_ascii_uppercase().as_str(){"GET"=>FetchMethod::Get,"HEAD"=>FetchMethod::Head,_=>return Err("only GET and HEAD are supported".into())},
                ("redirect",Val::Text(mode))=>request.follow_redirects=match mode.as_str(){"follow"=>true,"error"=>false,_=>return Err("unsupported redirect mode".into())},
                ("credentials",Val::Text(mode)) if mode=="omit"=>{},
                ("headers",Val::Object(id))=>{
                    for (key,value) in self.vm.object(*id)?{
                        let name=key.to_ascii_lowercase();
                        let Val::Text(value)=value else{return Err("Fetch header value must be string".into())};
                        if !fetch_policy::request_header(&name,value)||request.headers.contains_key(&name){return Err("unsupported or duplicate Fetch header".into())}
                        request.headers.insert(name,value.clone());
                    }
                },
                _=>return Err("unsupported Fetch option".into())
            }
        }
        Ok(request)
    }
    fn call_function(&mut self,name:&str,args:Vec<Val>)->R<Val>{
        self.invoke(name,args,Val::Undefined,false)
    }
    fn invoke(&mut self,name:&str,args:Vec<Val>,receiver:Val,constructing:bool)->R<Val>{
        self.tick()?;if self.depth>=20{return Err("call depth".into())}
        let f=self.vm.functions.get(name).cloned().ok_or("unknown function")?;
        if f.prototype.is_some()&&!constructing{return Err("class constructor requires new".into())}
        let mut vars:HashMap<String,Val>=f.params.iter().enumerate().map(|(i,k)|(k.clone(),args.get(i).cloned().unwrap_or(Val::Undefined))).collect();
        if !f.arrow{vars.insert("this".into(),receiver);}
        let env=Environment{vars,parent:f.environment,captured:false};
        let locals=if let Some(i)=self.vm.environments.iter().position(Option::is_none){self.vm.environments[i]=Some(env);i}else{
            if self.vm.environments.len()>=128{return Err("environment limit".into())}
            let i=self.vm.environments.len();self.vm.environments.push(Some(env));i
        };
        if f.async_fn{
            let target=self.vm.new_promise()?;
            self.resume_async(AsyncFrame{target,locals,body:f.body,pos:0,destination:AwaitDestination::Discard},None)?;
            return Ok(Val::Promise(target))
        }
        let result={
            let mut p=Parser{ts:f.body,pos:0,dom:&mut *self.dom,vm:&mut *self.vm,locals:Some(locals),returned:None,depth:self.depth+1,loop_depth:0,flow:Flow::Normal,in_function:true};
            p.program().map(|_|p.returned.take().unwrap_or(Val::Undefined))
        };
        if self.vm.environments[locals].as_ref().is_some_and(|e|!e.captured){self.vm.environments[locals]=None;}
        result
    }
    fn promise_callback(&mut self)->R<Option<String>>{
        if matches!(self.peek(),Token::Id(s) if s=="null"||s=="undefined"){self.next();return Ok(None)}
        let name=self.callback()?;
        if !self.vm.functions.contains_key(&name){return Err("unsupported Promise callback".into())}
        Ok(Some(name))
    }
    fn promise_static(&mut self,depth:usize)->R<Val>{
        let method=self.property()?;
        if !matches!(method.as_str(),"resolve"|"reject"|"all"|"race"|"allSettled"){return Err("unsupported Promise static method".into())}
        let args=self.args(depth)?;
        if args.len()>1{return Err("Promise supports one argument".into())}
        let value=args.into_iter().next().unwrap_or(Val::Undefined);
        let mode=match method.as_str(){"all"=>Some(AggregateMode::All),"race"=>Some(AggregateMode::Race),"allSettled"=>Some(AggregateMode::AllSettled),_=>None};
        if let Some(mode)=mode{
            let Val::Array(id)=value else{return Err("Promise aggregate expects an array".into())};
            let items=self.vm.array(id)?.clone();
            return self.vm.aggregate_promise(mode,items)
        }
        if method=="resolve"{if let Val::Promise(id)=&value{return Ok(Val::Promise(*id))}}
        let id=self.vm.new_promise()?;
        self.vm.settle_promise(id,if method=="resolve"{Ok(value)}else{Err(value)})?;
        Ok(Val::Promise(id))
    }
    fn promise_method(&mut self,id:usize,key:&str)->R<Val>{
        if !matches!(key,"then"|"catch"|"finally"){return Err("unsupported Promise method".into())}
        self.expect('(')?;
        let first=if self.peek()==&Token::P(')'){None}else{self.promise_callback()?};
        if key=="finally"{
            self.expect(')')?;let target=self.vm.new_promise()?;
            let reaction=if let Some(callback)=first{Reaction::Finally{target,callback}}else{Reaction::Then{target,fulfilled:None,rejected:None}};
            self.vm.attach_reaction(id,reaction)?;return Ok(Val::Promise(target))
        }
        let (fulfilled,rejected)=if key=="then"{
            let second=if self.eat(','){self.promise_callback()?}else{None};
            (first,second)
        }else{(None,first)};
        self.expect(')')?;
        let target=self.vm.new_promise()?;
        self.vm.attach_reaction(id,Reaction::Then{target,fulfilled,rejected})?;
        Ok(Val::Promise(target))
    }
    fn callback(&mut self)->R<String>{
        let Val::Function(name)=self.primary(0)? else{return Err("callback must be a function".into())};Ok(name)
    }
    fn args(&mut self,depth:usize)->R<Vec<Val>>{
        self.expect('(')?;let mut out=vec![];if self.eat(')'){return Ok(out)}
        loop{if out.len()>=32{return Err("argument limit".into())}out.push(self.expr(depth+1,0)?);if self.eat(')'){return Ok(out)}self.expect(',')?;}
    }
    fn program(&mut self)->R<()>{while self.peek()!=&Token::End&&self.returned.is_none()&&self.flow==Flow::Normal{self.tick()?;self.statement()?;}Ok(())}
    fn peek(&self)->&Token{self.ts.get(self.pos).unwrap_or(&Token::End)}
    fn next(&mut self)->Token{let t=self.peek().clone();self.pos+=1;t}
    fn eat(&mut self,c:char)->bool{if self.peek()==&Token::P(c){self.pos+=1;true}else{false}}
    fn expect(&mut self,c:char)->R<()>{if self.eat(c){Ok(())}else{Err(format!("expected {c}"))}}
    fn id(&mut self)->R<String>{match self.next(){Token::Id(v)=>Ok(v),_=>Err("identifier expected".into())}}
    fn property(&mut self)->R<String>{self.expect('.')?;self.id()}
    fn find(&self,sel:&str)->Option<usize>{
        self.dom.descendants(0).into_iter().find(|&i|self.dom.selector_matches(i,sel))
    }
    fn document(&mut self,depth:usize)->R<Val>{
        let name=self.property()?;
        match name.as_str(){
            "title"=>Ok(Val::Text(self.dom.title())),
            "body"=>Ok(self.find("body").map(Val::Node).unwrap_or(Val::Null)),
            "documentElement"=>Ok(self.find("html").map(Val::Node).unwrap_or(Val::Null)),
            "readyState"=>Ok(Val::Text(if self.vm.loading{"loading"}else{"complete"}.into())),
            "createElement"=>{let a=self.args(depth)?;let tag=a.first().ok_or("tag expected")?.text();Ok(Val::Node(self.dom.create_element(&tag)?))},
            "createTextNode"=>{let a=self.args(depth)?;let text=a.first().ok_or("text expected")?.text();Ok(Val::Node(self.dom.create_text_node(&text)?))},
            "getElementsByTagName"|"getElementsByClassName"=>{let a=self.args(depth)?;let value=a.first().ok_or("query expected")?.text();self.element_query(0,&name,&value)},
            "querySelectorAll"=>{let a=self.args(depth)?;let sel=a.first().ok_or("selector expected")?.text();self.element_query(0,"querySelectorAll",&sel)},
            "getElementById"|"querySelector"=>{self.expect('(')?;let mut s=self.expr(depth+1,0)?.text();self.expect(')')?;if name=="getElementById"{s=format!("#{s}");}Ok((if name=="getElementById"{self.dom.document_order().into_iter().find(|&i|self.dom.nodes[i].attr("id")==s.strip_prefix('#'))}else{self.find(&s)}).map(Val::Node).unwrap_or(Val::Null))},
            _=>Err("unsupported document API".into())
        }
    }
    fn element_query(&mut self,root:usize,key:&str,value:&str)->R<Val>{
        if value.len()>1024{return Err("DOM query limit".into())}
        let query=value.to_ascii_lowercase();
        let classes:Vec<_>=value.split_whitespace().collect();
        let nodes=self.dom.descendants(root).into_iter().filter(|&i|{
            let tag=self.dom.tag(i);if tag.is_empty(){return false}
            match key{
                "getElementsByTagName"=>query=="*"||tag==query,
                "getElementsByClassName"=>!classes.is_empty()&&self.dom.nodes[i].attr("class").is_some_and(|c|classes.iter().all(|name|c.split_whitespace().any(|x|x==*name))),
                _=>self.dom.selector_matches(i,value)
            }
        }).take(128).map(Val::Node).collect::<Vec<_>>();
        if key=="querySelector"{Ok(nodes.into_iter().next().unwrap_or(Val::Null))}
        else{self.vm.new_array(nodes)}
    }
    fn read_prop(&mut self,v:Val,key:&str)->R<Val>{
        match (v,key){(Val::Node(i),"textContent"|"innerText")=>Ok(Val::Text(self.dom.text_content(i))),
            (Val::Node(i),"tagName")=>Ok(Val::Text(self.dom.tag(i).to_ascii_uppercase())),(Val::Node(i),"id"|"className")=>Ok(Val::Text(self.dom.nodes[i].attr(if key=="id"{"id"}else{"class"}).unwrap_or("").into())),(Val::Node(i),"parentElement")=>Ok(self.dom.nodes[i].parent.filter(|&p|p!=0).map(Val::Node).unwrap_or(Val::Null)),
            (Val::Node(i),"nodeType")=>Ok(Val::Num(if i==0{9.}else if self.dom.tag(i).is_empty(){3.}else{1.})),
            (Val::Node(i),"nodeName")=>Ok(Val::Text(if i==0{"#document".into()}else if self.dom.tag(i).is_empty(){"#text".into()}else{self.dom.tag(i).to_ascii_uppercase()})),
            (Val::Node(i),"nodeValue")=>Ok(match &self.dom.nodes[i].kind{super::Kind::Text(t)=>Val::Text(t.clone()),_=>Val::Null}),
            (Val::Node(i),"parentNode")=>Ok(self.dom.nodes[i].parent.map(Val::Node).unwrap_or(Val::Null)),
            (Val::Node(i),"childNodes")=>{let nodes=self.dom.nodes[i].children.iter().take(128).copied().map(Val::Node).collect();self.vm.new_array(nodes)},
            (Val::Node(i),"firstChild"|"lastChild")=>Ok((if key=="firstChild"{self.dom.nodes[i].children.first()}else{self.dom.nodes[i].children.last()}).copied().map(Val::Node).unwrap_or(Val::Null)),
            (Val::Node(i),"nextSibling"|"previousSibling"|"nextElementSibling"|"previousElementSibling")=>Ok(self.dom.sibling(i,key.starts_with("next"),key.contains("Element")).map(Val::Node).unwrap_or(Val::Null)),
            (Val::Storage(session),"length") if self.vm.storage_context.is_some()=>Ok(Val::Num(self.vm.storage_areas[session as usize].len() as f64)),
            (Val::Response(id),k)=>{
                let r=self.vm.responses.get(id).ok_or("invalid response")?;
                match k{"status"=>Ok(Val::Num(r.data.status as f64)),"ok"=>Ok(Val::Bool((200..300).contains(&r.data.status))),"url"=>Ok(Val::Text(r.data.url.clone())),"bodyUsed"=>Ok(Val::Bool(r.used)),"headers"=>Ok(Val::Headers(id)),"redirected"=>Ok(Val::Bool(r.data.redirected)),_=>Err("unsupported Response property".into())}
            },
            (Val::Node(i),"children")=>{let nodes=self.dom.nodes[i].children.iter().copied().filter(|&n|!self.dom.tag(n).is_empty()).take(128).map(Val::Node).collect();self.vm.new_array(nodes)},
            (Val::Node(i),"childElementCount")=>Ok(Val::Num(self.dom.nodes[i].children.iter().filter(|&&n|!self.dom.tag(n).is_empty()).count() as f64)),
            (Val::Node(i),"firstElementChild"|"lastElementChild")=>{
                let mut children=self.dom.nodes[i].children.iter().copied().filter(|&n|!self.dom.tag(n).is_empty());
                let child=if key=="firstElementChild"{children.next()}else{children.next_back()};
                Ok(child.map(Val::Node).unwrap_or(Val::Null))
            },
            (Val::Node(i),"isConnected")=>Ok(Val::Bool(self.dom.connected(i))),
            (Val::Node(i),"value")=>Ok(Val::Text(self.dom.nodes[i].attr("value").unwrap_or("").into())),
            (Val::Text(s),"length")=>Ok(Val::Num(s.encode_utf16().count() as f64)),(v @ (Val::Array(_)|Val::Object(_)|Val::Function(_)),k)=>self.vm.collection_get(&v,k),_=>Err("unsupported property".into())}
    }
    fn method(&mut self,v:Val,key:&str,a:Vec<Val>)->R<Val>{
        let first=a.first().map(Val::text).unwrap_or_default();
        match v{
            Val::Storage(session)=>{
                if self.vm.storage_context.is_none(){return Err("storage disabled".into())}
                let area=&mut self.vm.storage_areas[session as usize];
                match (key,a.as_slice()){
                    ("getItem",[key])=>Ok(area.get(&key.text()).map(|v|Val::Text(v.into())).unwrap_or(Val::Null)),
                    ("key",[index])=>{let n=index.number()?;Ok(if n.is_finite()&&n>=0.&&n.fract()==0.{area.key(n as usize).map(|v|Val::Text(v.into())).unwrap_or(Val::Null)}else{Val::Null})},
                    ("setItem",[key,value])=>{area.set(key.text(),value.text())?;Ok(Val::Undefined)},
                    ("removeItem",[key])=>{area.remove(&key.text());Ok(Val::Undefined)},
                    ("clear",[])=>{area.clear();Ok(Val::Undefined)},
                    _=>Err("unsupported Storage method or arguments".into())
                }
            },
            Val::Headers(id) if key=="get"||key=="has"=>{
                let [Val::Text(name)]=a.as_slice()else{return Err("Headers requires one name".into())};
                let name=name.to_ascii_lowercase();
                let record=self.vm.responses.get(id).ok_or("invalid response headers")?;
                let value=record.data.headers.get(&name);
                Ok(if key=="has"{Val::Bool(value.is_some())}else{value.cloned().map(Val::Text).unwrap_or(Val::Null)})
            },
            Val::Response(id) if key=="text"||key=="json"=>{
                if !a.is_empty(){return Err("Response body method requires no arguments".into())}
                let promise=self.vm.new_promise()?;
                let record=self.vm.responses.get_mut(id).ok_or("invalid response")?;
                let result=if record.used{Err(Val::Text("Response body already used".into()))}
                else{
                    record.used=true;let body=record.data.body.clone();
                    if key=="text"{Ok(Val::Text(body))}
                    else{
                        let arrays=self.vm.arrays.clone();let objects=self.vm.objects.clone();let next_heap=self.vm.next_heap;
                        match json::parse(&body,self.vm){
                            Ok(v)=>Ok(v),
                            Err(e)=>{self.vm.arrays=arrays;self.vm.objects=objects;self.vm.next_heap=next_heap;Err(Val::Text(e))}
                        }
                    }
                };
                self.vm.settle_promise(promise,result)?;Ok(Val::Promise(promise))
            },
            Val::Text(s)=>Ok(match key{
                "trim"=>Val::Text(s.trim().into()),"toLowerCase"=>Val::Text(s.to_lowercase()),"toUpperCase"=>Val::Text(s.to_uppercase()),
                "includes"=>Val::Bool(s.contains(&first)),"startsWith"=>Val::Bool(s.starts_with(&first)),"endsWith"=>Val::Bool(s.ends_with(&first)),
                "indexOf"=>Val::Num(s.find(&first).map(|i|s[..i].encode_utf16().count() as f64).unwrap_or(-1.)),
                "replace"=>{let replacement=a.get(1).map(Val::text).unwrap_or_default();if s.len()+replacement.len()>16384{return Err("string limit".into())}Val::Text(s.replacen(&first,&replacement,1))},
                "split"=>{let items:Vec<_>=if first.is_empty(){s.chars().take(128).map(|c|Val::Text(c.to_string())).collect()}else{s.split(&first).take(128).map(|t|Val::Text(t.into())).collect()};self.vm.new_array(items)?},
                _=>return Err("unsupported string method".into())
            }),
            Val::Array(id) if matches!(key,"push"|"pop"|"shift"|"unshift"|"reverse")=>{
                let items=self.vm.array_mut(id)?;
                match key{
                    "push"|"unshift"=>{if items.len()+a.len()>128{return Err("array limit".into())}
                        if key=="push"{items.extend(a)}else{items.splice(0..0,a);}
                        Ok(Val::Num(items.len() as f64))},
                    "pop"=>Ok(items.pop().unwrap_or(Val::Undefined)),
                    "shift"=>Ok(if items.is_empty(){Val::Undefined}else{items.remove(0)}),
                    _=>{items.reverse();Ok(Val::Array(id))}
                }
            },
            Val::Array(id) if matches!(key,"map"|"filter"|"forEach"|"some"|"every"|"reduce")=>{
                let Some(Val::Function(name))=a.first()else{return Err("array callback expected".into())};
                let len=self.vm.array(id)?.len();let mut out=vec![];
                if key=="reduce"{
                    let (mut acc,start)=if let Some(v)=a.get(1){(v.clone(),0)}else{(self.vm.array(id)?.first().cloned().ok_or("reduce of empty array")?,1)};
                    for i in start..len{let Some(v)=self.vm.array(id)?.get(i).cloned()else{continue};acc=self.call_function(name,vec![acc,v,Val::Num(i as f64),Val::Array(id)])?;}return Ok(acc)
                }
                for i in 0..len{
                    let Some(v)=self.vm.array(id)?.get(i).cloned()else{if key=="map"{out.push(Val::Undefined);}continue};
                    let result=self.call_function(name,vec![v.clone(),Val::Num(i as f64),Val::Array(id)])?;
                    match key{"map"=>out.push(result),"filter"=>if result.truth(){out.push(v)},"some"=>if result.truth(){return Ok(Val::Bool(true))},"every"=>if !result.truth(){return Ok(Val::Bool(false))},_=>{}}
                }
                match key{"some"=>Ok(Val::Bool(false)),"every"=>Ok(Val::Bool(true)),"forEach"=>Ok(Val::Undefined),_=>self.vm.new_array(out)}
            },
            Val::Array(id) if key=="slice"=>{
                let items=self.vm.array(id)?;let len=items.len() as i64;
                let index=|v:&Val|->R<usize>{let n=v.number()? as i64;Ok(if n<0{(len+n).max(0)}else{n.min(len)} as usize)};
                let start=a.first().map(index).transpose()?.unwrap_or(0);let end=a.get(1).map(index).transpose()?.unwrap_or(items.len()).max(start);
                let result=items[start..end].to_vec();self.vm.new_array(result)
            },
            Val::Array(id) if key=="includes"||key=="indexOf"=>{
                let items=self.vm.array(id)?;let sought=a.first().unwrap_or(&Val::Undefined);
                let len=items.len() as i64;let from=a.get(1).map(Val::number).transpose()?.unwrap_or(0.) as i64;
                let start=if from<0{(len+from).max(0)}else{from.min(len)} as usize;
                let i=items.iter().enumerate().skip(start).find(|(_,v)|*v==sought||key=="includes"&&matches!((*v,sought),(Val::Num(a),Val::Num(b)) if a.is_nan()&&b.is_nan())).map(|(i,_)|i);
                Ok(if key=="includes"{Val::Bool(i.is_some())}else{Val::Num(i.map(|i|i as f64).unwrap_or(-1.))})
            },
            Val::Array(id) if key=="join"=>{
                let items=self.vm.array(id)?;let sep=a.first().map(Val::text).unwrap_or(",".into());let mut out=String::new();
                for (i,v) in items.iter().enumerate(){let t=if matches!(v,Val::Null|Val::Undefined){String::new()}else{v.text()};if out.len()+t.len()+sep.len()>16384{return Err("string limit".into())}if i>0{out.push_str(&sep)}out.push_str(&t)}Ok(Val::Text(out))
            },
            Val::Object(id)=>{
                if key=="hasOwnProperty"{
                    return Ok(Val::Bool(self.vm.object(id)?.contains_key(&first)))
                }
                let Some(Val::Function(name))=self.vm.property_value(id,key)?else{return Err("unsupported object method".into())};
                self.invoke(&name,a,Val::Object(id),false)
            },
            Val::Node(i) if matches!(key,"querySelector"|"querySelectorAll"|"getElementsByTagName"|"getElementsByClassName")=>self.element_query(i,key,&first),
            Val::Node(i) if key=="closest"=>{
                let mut at=Some(i);for _ in 0..130{
                    let Some(n)=at else{break};if n!=0&&self.dom.selector_matches(n,&first){return Ok(Val::Node(n))}
                    at=self.dom.nodes[n].parent;
                }Ok(Val::Null)
            },
            Val::Node(i) if matches!(key,"appendChild"|"insertBefore"|"removeChild"|"remove")=>{
                if key=="remove"{if !a.is_empty(){return Err("remove expects no arguments".into())}self.dom.remove_node(i)?;return Ok(Val::Undefined)}
                let Some(Val::Node(child))=a.first()else{return Err("node expected".into())};
                match key{
                    "appendChild"=>self.dom.append_child(i,*child)?,
                    "removeChild"=>self.dom.remove_child(i,*child)?,
                    _=>{let before=match a.get(1){Some(Val::Node(n))=>Some(*n),Some(Val::Null)=>None,_=>return Err("reference node or null expected".into())};self.dom.insert_before(i,*child,before)?;}
                }
                Ok(Val::Node(*child))
            },
            Val::Node(i) if key=="matches"=>Ok(Val::Bool(self.dom.selector_matches(i,&first))),
            Val::Node(i) if key=="contains"=>{
                let Some(Val::Node(child))=a.first()else{return Ok(Val::Bool(false))};
                let mut p=Some(*child);for _ in 0..130{let Some(n)=p else{break};if n==i{return Ok(Val::Bool(true))}p=self.dom.nodes[n].parent;}Ok(Val::Bool(false))
            },
            Val::Node(i) if key=="hasAttribute"=>Ok(Val::Bool(self.dom.nodes[i].attr(&first).is_some())),
            _=>Err("unsupported method".into())
        }
    }
    fn builtin(&mut self,namespace:&str,depth:usize)->R<Val>{
        let method=self.property()?;let args=self.args(depth)?;
        if namespace=="Object"{
            match (method.as_str(),args.as_slice()){
                ("create",[proto])=>{
                    let p=self.vm.prototype_argument(proto)?;
                    let v=self.vm.new_object(HashMap::new())?;
                    if let Val::Object(id)=v{self.vm.set_prototype(id,p)?;return Ok(Val::Object(id))}
                    return Err("invalid object allocation".into())
                },
                ("getPrototypeOf",[Val::Object(id)])=>{self.vm.object(*id)?;return Ok(self.vm.prototypes.get(id).copied().map(Val::Object).unwrap_or(Val::Null))},
                ("setPrototypeOf",[Val::Object(id),proto])=>{let p=self.vm.prototype_argument(proto)?;self.vm.set_prototype(*id,p)?;return Ok(Val::Object(*id))},
                ("hasOwn",[Val::Object(id),key])=>return Ok(Val::Bool(self.vm.object(*id)?.contains_key(&key.text()))),
                ("hasOwn",[Val::Array(id),key])=>{let a=self.vm.array(*id)?;let k=key.text();return Ok(Val::Bool(k=="length"||Runtime::array_index(&k).is_some_and(|i|i<a.len())))},
                _=>{}
            }
        }
        if args.len()!=1{return Err("builtin requires exactly one argument".into())}
        let v=&args[0];
        match (namespace,method.as_str()){
            ("JSON","parse")=>json::parse(&v.text(),self.vm),
            ("JSON","stringify")=>json::stringify(v,self.vm),
            ("Array","isArray")=>Ok(Val::Bool(matches!(v,Val::Array(_)))),
            ("Object","keys"|"values"|"entries")=>{
                let pairs:Vec<(String,Val)>=match v{
                    Val::Object(id)=>{let o=self.vm.object(*id)?;let mut keys:Vec<_>=o.keys().filter(|k|self.vm.enumerable(*id,k)).collect();keys.sort();keys.into_iter().map(|k|(k.clone(),o[k].clone())).collect()},
                    Val::Array(id)=>self.vm.array(*id)?.iter().enumerate().map(|(i,v)|(i.to_string(),v.clone())).collect(),
                    _=>return Err("unsupported Object input".into())
                };
                let mut out=vec![];for (k,v) in pairs{out.push(match method.as_str(){"keys"=>Val::Text(k),"values"=>v,_=>self.vm.new_array(vec![Val::Text(k),v])?});}self.vm.new_array(out)
            },
            _=>Err("unsupported builtin".into())
        }
    }
    fn primary(&mut self,depth:usize)->R<Val>{
        if depth>32{return Err("expression depth".into())}self.tick()?;
        let mut v=if let Some((params,end))=self.arrow_header(){self.pos=end;let body=self.arrow_body(depth)?;let name=self.register_function(params,body)?;self.vm.functions.get_mut(&name).ok_or("unknown function")?.arrow=true;Val::Function(name)}else{match self.next(){
            Token::Str(v)=>Val::Text(v),Token::Num(v)=>Val::Num(v),
            Token::Id(s)=>match s.as_str(){"await"=>return Err("await requires a supported standalone async statement".into()),"async"=>{if self.id()? !="function"{return Err("only async function expressions are supported".into())}let params=self.params()?;let body=self.capture('{','}')?;let name=self.register_function(params,body)?;self.vm.functions.get_mut(&name).ok_or("unknown function")?.async_fn=true;Val::Function(name)},"new"=>{let name=self.id()?;let args=self.args(depth)?;if matches!(name.as_str(),"Error"|"TypeError"|"RangeError"){self.error_value(&name,args)?}else{self.construct(&name,args)?}},"function"=>{let params=self.params()?;let body=self.capture('{','}')?;Val::Function(self.register_function(params,body)?)},"Promise"=>self.promise_static(depth)?,"JSON"|"Object"|"Array"=>self.builtin(&s,depth)?,"Math"=>{let key=self.property()?;if key=="PI"{Val::Num(std::f64::consts::PI)}else{let a=self.args(depth)?;let n=a.first().ok_or("argument expected")?.number()?;Val::Num(match key.as_str(){"abs"=>n.abs(),"floor"=>n.floor(),"ceil"=>n.ceil(),"round"=>(n+0.5).floor(),"sqrt"=>n.sqrt(),"pow"=>n.powf(a.get(1).ok_or("argument expected")?.number()?),"min"=>a.iter().try_fold(f64::INFINITY,|acc,v|Ok::<f64,String>(acc.min(v.number()?)))?,"max"=>a.iter().try_fold(f64::NEG_INFINITY,|acc,v|Ok::<f64,String>(acc.max(v.number()?)))?,_=>return Err("unsupported Math function".into())})}},"true"=>Val::Bool(true),"false"=>Val::Bool(false),"null"=>Val::Null,"undefined"=>Val::Undefined,"NaN"=>Val::Num(f64::NAN),"Infinity"=>Val::Num(f64::INFINITY),"void"=>{self.primary(depth+1)?;Val::Undefined},"typeof"=>{if let Token::Id(name)=self.peek().clone(){let simple=!matches!(self.ts.get(self.pos+1),Some(Token::P('.'|'['|'(')));if simple&&!matches!(name.as_str(),"true"|"false"|"null"|"undefined"|"NaN"|"Infinity"|"document"|"Math"|"typeof"|"void")&&self.lookup(&name).is_err(){self.next();Val::Text(if self.vm.functions.contains_key(&name)||name=="fetch"&&self.vm.fetch_enabled{"function"}else{"undefined"}.into())}else{Val::Text(self.primary(depth+1)?.type_name().into())}}else{Val::Text(self.primary(depth+1)?.type_name().into())}},"document"=>self.document(depth)?,_=>if self.peek()==&Token::P('('){let a=self.args(depth)?;self.call(&s,a)?}else{self.lookup(&s)?}},
            Token::P('(')=>{let v=self.expr(depth+1,0)?;self.expect(')')?;v},
            Token::P('-')=>Val::Num(-self.primary(depth+1)?.number()?),
            Token::P('+')=>Val::Num(self.primary(depth+1)?.number()?),
            Token::P('~')=>Val::Num((!js_lex::uint32(self.primary(depth+1)?.number()?) as i32) as f64),
            Token::P('!')=>Val::Bool(!self.primary(depth+1)?.truth()),
            Token::P('[')=>{let mut a=vec![];if !self.eat(']'){loop{if a.len()>=128{return Err("array limit".into())}a.push(self.expr(depth+1,0)?);if self.eat(']'){break}self.expect(',')?;}}self.vm.new_array(a)?},
            Token::P('{')=>{let mut a=HashMap::new();if !self.eat('}'){loop{if a.len()>=128{return Err("object limit".into())}let k=match self.next(){Token::Id(k)|Token::Str(k)=>k,_=>return Err("property expected".into())};self.expect(':')?;a.insert(k,self.expr(depth+1,0)?);if self.eat('}'){break}self.expect(',')?;}}self.vm.new_object(a)?},
            _=>return Err("expression expected".into())
        }};
        loop{if self.eat('.') {let key=self.id()?;if let Val::Promise(id)=&v{let id=*id;v=self.promise_method(id,&key)?;}else if key=="getAttribute"&&self.peek()==&Token::P('('){let a=self.args(depth)?;let k=a.first().ok_or("attribute expected")?.text();let Val::Node(i)=v else{return Err("element expected".into())};v=self.dom.nodes[i].attr(&k).map(|s|Val::Text(s.into())).unwrap_or(Val::Null);}else if self.peek()==&Token::P('('){let a=self.args(depth)?;v=self.method(v,&key,a)?;}else{v=self.read_prop(v,&key)?;}}
            else if self.peek()==&Token::P('('){let Val::Function(name)=v else{return Err("value is not callable".into())};let args=self.args(depth)?;v=self.call_function(&name,args)?;}
            else if self.eat('['){let idx=self.expr(depth+1,0)?;self.expect(']')?;v=self.vm.collection_get(&v,&idx.text())?;}
            else{break}}
        Ok(v)
    }
    fn precedence(t:&Token)->Option<(String,u8)>{
        match t{
            Token::Id(s) if s=="instanceof"=>Some((s.clone(),7)),
            Token::Op(s)=>Some((s.clone(),match s.as_str(){"||"|"??"=>1,"&&"=>2,"|"=>3,"^"=>4,"&"=>5,"=="|"==="|"!="|"!=="=>6,"<"|">"|"<="|">="=>7,"<<"|">>"|">>>"=>8,_=>return None})),
            Token::P(c @ ('+'|'-'))=>Some((c.to_string(),9)),
            Token::P(c @ ('*'|'/'|'%'))=>Some((c.to_string(),10)),_=>None
        }
    }
    // Consume supported expression syntax without evaluating it (no calls, DOM changes or lookups).
    fn skip_expr(&mut self,depth:usize,min:u8)->R<()>{
        if depth>32{return Err("expression depth".into())}self.tick()?;
        if let Some((_,end))=self.arrow_header(){self.pos=end;self.arrow_body(depth)?;return Ok(())}
        match self.next(){
            Token::Id(s) if s=="await"=>return Err("await requires a supported standalone async statement".into()),
            Token::Id(s) if s=="async"=>{if self.id()? !="function"{return Err("unsupported async expression".into())}self.params()?;self.capture('{','}')?;},
            Token::Id(s) if s=="function"=>{self.params()?;self.capture('{','}')?;},
            Token::Id(s) if s=="new"=>{self.id()?;self.expect('(')?;if !self.eat(')'){loop{self.skip_expr(depth+1,0)?;if self.eat(')'){break}self.expect(',')?;}}},
            Token::Id(s) if s=="typeof"||s=="void"=>self.skip_primary(depth+1)?,
            Token::Id(_)|Token::Str(_)|Token::Num(_)=>{},
            Token::P(c @ ('-'|'!'|'+'|'~'))=>{let _=c;self.skip_primary(depth+1)?;},
            Token::P('(')=>{self.skip_expr(depth+1,0)?;self.expect(')')?;},
            Token::P('[')=>{if !self.eat(']'){loop{self.skip_expr(depth+1,0)?;if self.eat(']'){break}self.expect(',')?;}}},
            Token::P('{')=>{if !self.eat('}'){loop{match self.next(){Token::Id(_)|Token::Str(_)=>{},_=>return Err("property expected".into())}self.expect(':')?;self.skip_expr(depth+1,0)?;if self.eat('}'){break}self.expect(',')?;}}},
            _=>return Err("expression expected".into())
        }
        self.skip_postfix(depth)?;
        while let Some((_,prec))=Self::precedence(self.peek()){if prec<min{break}self.next();self.skip_expr(depth+1,prec+1)?;}
        if min==0&&self.eat('?'){self.skip_expr(depth+1,0)?;self.expect(':')?;self.skip_expr(depth+1,0)?;}
        Ok(())
    }
    fn skip_primary(&mut self,depth:usize)->R<()>{self.skip_expr(depth,11)}
    fn skip_postfix(&mut self,depth:usize)->R<()>{
        loop{
            if self.eat('.') {self.id()?;}
            else if self.eat('['){self.skip_expr(depth+1,0)?;self.expect(']')?;}
            else if self.eat('('){if !self.eat(')'){loop{self.skip_expr(depth+1,0)?;if self.eat(')'){break}self.expect(',')?;}}}
            else{break}
        }Ok(())
    }
    fn binary(op:&str,lhs:Val,rhs:Val)->R<Val>{
        if matches!(op,"=="|"==="|"!="|"!=="){
            let strict=match (&lhs,&rhs){(Val::Num(a),Val::Num(b))=>a==b,(Val::Text(a),Val::Text(b))=>a==b,(Val::Bool(a),Val::Bool(b))=>a==b,(Val::Null,Val::Null)|(Val::Undefined,Val::Undefined)=>true,(Val::Node(a),Val::Node(b))|(Val::Promise(a),Val::Promise(b))|(Val::Response(a),Val::Response(b))|(Val::Headers(a),Val::Headers(b))=>a==b,(Val::Function(a),Val::Function(b))=>a==b,(Val::Storage(a),Val::Storage(b))=>a==b,(Val::Array(a),Val::Array(b))=>a==b,(Val::Object(a),Val::Object(b))=>a==b,_=>false};
            let eq=strict||matches!(op,"=="|"!=")&&(matches!((&lhs,&rhs),(Val::Null,Val::Undefined)|(Val::Undefined,Val::Null))||matches!((&lhs,&rhs),(Val::Num(_),Val::Text(_))|(Val::Text(_),Val::Num(_))|(Val::Bool(_),Val::Num(_)|Val::Text(_))|(Val::Num(_)|Val::Text(_),Val::Bool(_)))&&lhs.number()?==rhs.number()?);
            return Ok(Val::Bool(if op.starts_with('!'){!eq}else{eq}))
        }
        if matches!(op,"<"|">"|"<="|">="){
            if let (Val::Text(a),Val::Text(b))=(&lhs,&rhs){return Ok(Val::Bool(match op{"<"=>a<b,">"=>a>b,"<="=>a<=b,_=>a>=b}))}
            let a=lhs.number()?;let b=rhs.number()?;return Ok(Val::Bool(match op{"<"=>a<b,">"=>a>b,"<="=>a<=b,_=>a>=b}))
        }
        if op=="+"&&(matches!(&lhs,Val::Text(_))||matches!(&rhs,Val::Text(_))){
            let a=lhs.text();let b=rhs.text();if a.len()+b.len()>16384{return Err("string limit".into())}return Ok(Val::Text(a+&b))
        }
        let a=lhs.number()?;let b=rhs.number()?;
        if matches!(op,"&"|"|"|"^"|"<<"|">>"|">>>"){
            let a=js_lex::uint32(a);let b=js_lex::uint32(b);let shift=b&31;
            return Ok(Val::Num(match op{
                "&"=>((a&b) as i32) as f64,"|"=>((a|b) as i32) as f64,"^"=>((a^b) as i32) as f64,
                "<<"=>(a.wrapping_shl(shift) as i32) as f64,">>"=>((a as i32)>>shift) as f64,
                _=>(a>>shift) as f64
            }))
        }
        Ok(Val::Num(match op{"+"=>a+b,"-"=>a-b,"*"=>a*b,"%"=>a%b,"/"=>a/b,_=>return Err("unsupported operator".into())}))
    }
    fn expr(&mut self,depth:usize,min:u8)->R<Val>{
        if depth>32{return Err("expression depth".into())}
        let mut lhs=self.primary(depth+1)?;
        loop{
            let Some((op,prec))=Self::precedence(self.peek())else{break};
            if prec<min{break}self.next();
            if matches!(op.as_str(),"&&"|"||"|"??"){
                let skip=match op.as_str(){"&&"=>!lhs.truth(),"||"=>lhs.truth(),_=>!matches!(&lhs,Val::Null|Val::Undefined)};
                if skip{self.skip_expr(depth+1,prec+1)?;}else{lhs=self.expr(depth+1,prec+1)?;}
            }else{let rhs=self.expr(depth+1,prec+1)?;lhs=if op=="instanceof"{Val::Bool(self.vm.instance_of(&lhs,&rhs)?)}else{Self::binary(&op,lhs,rhs)?};}
        }
        if min==0&&self.eat('?'){
            if lhs.truth(){let yes=self.expr(depth+1,0)?;self.expect(':')?;self.skip_expr(depth+1,0)?;lhs=yes;}
            else{self.skip_expr(depth+1,0)?;self.expect(':')?;lhs=self.expr(depth+1,0)?;}
        }
        Ok(lhs)
    }
    fn set_node(&mut self,i:usize,key:String,v:Val)->R<()>{
        let text=v.text();if text.len()>16384{return Err("string limit".into())}
        match key.as_str(){
            "textContent"|"innerText"=>self.dom.set_text(i,&text)?,
            "nodeValue"=>{if matches!(&self.dom.nodes[i].kind,super::Kind::Text(_)){self.dom.set_text(i,if matches!(v,Val::Null){""}else{&text})?;}},
            "value"=>self.dom.set_attr(i,"value",&text),
            "className"=>self.dom.set_attr(i,"class",&text),
            "id"=>self.dom.set_attr(i,"id",&text),
            "style"=>return Err("use style.property".into()),
            _=>return Err("unsupported assignment".into())
        }Ok(())
    }
    fn collection_statement(&mut self,head:&str)->R<()>{
        let mut receiver=self.lookup(head)?;
        loop{
            self.tick()?;
            let key=if self.eat('.') {self.id()?}else if self.eat('['){let key=self.expr(0,0)?.text();self.expect(']')?;key}else{return Err("property expected".into())};
            if self.eat('='){let value=self.expr(0,0)?;return self.vm.collection_set(&receiver,&key,value)}
            if let Token::Op(op)=self.peek().clone(){
                if matches!(op.as_str(),"+="|"-="|"*="|"/="|"%="|"&="|"|="|"^="|"<<="|">>="|">>>="){self.next();let old=self.vm.collection_get(&receiver,&key)?;let rhs=self.expr(0,0)?;let value=Self::binary(&op[..op.len()-1],old,rhs)?;return self.vm.collection_set(&receiver,&key,value)}
            }
            if self.eat('+'){self.expect('+')?;let n=self.vm.collection_get(&receiver,&key)?.number()?;return self.vm.collection_set(&receiver,&key,Val::Num(n+1.))}
            if self.eat('-'){self.expect('-')?;let n=self.vm.collection_get(&receiver,&key)?.number()?;return self.vm.collection_set(&receiver,&key,Val::Num(n-1.))}
            if self.peek()==&Token::P('('){let args=self.args(0)?;self.method(receiver,&key,args)?;return Ok(())}
            receiver=self.vm.collection_get(&receiver,&key)?;
        }
    }
    // Only explicit language-level throws are catchable. Parser, policy and budget
    // failures still abort the transaction; never infer catchability from error text.
    fn raise(&mut self,value:Val)->R<()>{
        let message=format!("JavaScript throw: {}",value.text());
        self.vm.thrown=Some(value);Err(message)
    }
    fn catch_block(&mut self,name:Option<String>,body:Vec<Token>,error:Val)->R<()>{
        let Some(name)=name else{return self.block(body)};
        let parent=self.locals;
        let env=Environment{vars:HashMap::from([(name,error)]),parent,captured:false};
        let id=if let Some(i)=self.vm.environments.iter().position(Option::is_none){self.vm.environments[i]=Some(env);i}else{
            if self.vm.environments.len()>=128{return Err("environment limit".into())}
            let i=self.vm.environments.len();self.vm.environments.push(Some(env));i
        };
        self.locals=Some(id);
        let result=self.block(body);
        self.locals=parent;
        if self.vm.environments[id].as_ref().is_some_and(|e|e.captured){
            // A closure escaping the catch scope may also refer to the function frame.
            if let Some(p)=parent{if let Some(env)=self.vm.environments[p].as_mut(){env.captured=true;}}
        }else{self.vm.environments[id]=None;}
        result
    }
    fn try_statement(&mut self)->R<()>{
        let body=self.capture('{','}')?;
        let handler=if self.peek()==&Token::Id("catch".into()){
            self.next();let name=if self.eat('('){let n=self.id()?;self.expect(')')?;Some(n)}else{None};
            Some((name,self.capture('{','}')?))
        }else{None};
        let cleanup=if self.peek()==&Token::Id("finally".into()){self.next();Some(self.capture('{','}')?)}else{None};
        if handler.is_none()&&cleanup.is_none(){return Err("try requires catch or finally".into())}
        let mut completion=self.block(body);
        if completion.is_err(){
            if self.vm.thrown.is_none(){return completion}
            if let Some((name,body))=handler{
                let error=self.vm.thrown.take().ok_or("missing exception")?;
                self.returned=None;self.flow=Flow::Normal;
                completion=self.catch_block(name,body,error);
                if completion.is_err()&&self.vm.thrown.is_none(){return completion}
            }
        }
        if let Some(body)=cleanup{
            let prior_throw=self.vm.thrown.take();
            let prior_return=self.returned.take();
            let prior_flow=std::mem::replace(&mut self.flow,Flow::Normal);
            // A new throw, return, break or continue overrides the earlier completion.
            self.block(body)?;
            if self.returned.is_some()||self.flow!=Flow::Normal{return Ok(())}
            self.returned=prior_return;self.flow=prior_flow;self.vm.thrown=prior_throw;
        }
        completion
    }
    fn error_value(&mut self,name:&str,args:Vec<Val>)->R<Val>{
        if args.len()>1{return Err("Error constructor supports one argument".into())}
        let message=args.first().filter(|v|!matches!(v,Val::Undefined)).map(Val::text).unwrap_or_default();
        self.vm.new_object(HashMap::from([("name".into(),Val::Text(name.into())),("message".into(),Val::Text(message))]))
    }
    fn construct(&mut self,name:&str,args:Vec<Val>)->R<Val>{
        let Val::Function(function)=self.lookup(name)?else{return Err("constructor expected".into())};
        let prototype=self.vm.functions.get(&function).and_then(|f|f.prototype).ok_or("only class constructors are supported")?;
        let Val::Object(id)=self.vm.new_object(HashMap::new())?else{return Err("invalid instance allocation".into())};
        self.vm.set_prototype(id,Some(prototype))?;
        let value=self.invoke(&function,args,Val::Object(id),true)?;
        if matches!(value,Val::Object(_)|Val::Array(_)|Val::Function(_)|Val::Promise(_)|Val::Node(_)|Val::Response(_)){Ok(value)}else{Ok(Val::Object(id))}
    }
    fn class_statement(&mut self)->R<()>{
        let name=self.id()?;
        if name.starts_with("$callback")||matches!(name.as_str(),"this"|"Object"|"Array"|"Promise"|"JSON"|"Error"|"TypeError"|"RangeError"){return Err("reserved class name".into())}
        let inherited=if self.peek()==&Token::Id("extends".into()){
            self.next();let base=self.id()?;
            let Val::Function(id)=self.lookup(&base)?else{return Err("base class expected".into())};
            let f=self.vm.functions.get(&id).cloned().ok_or("unknown base class")?;
            if f.prototype.is_none(){return Err("base class expected".into())}Some(f)
        }else{None};
        self.expect('{')?;
        let Val::Object(proto)=self.vm.new_object(HashMap::new())?else{return Err("invalid class prototype".into())};
        if let Some(f)=&inherited{self.vm.set_prototype(proto,f.prototype)?;}
        let mut constructor=None;let mut count=0;
        while !self.eat('}'){
            self.tick()?;count+=1;if count>24{return Err("class method limit".into())}
            let method=self.id()?;
            let params=self.params()?;
            if params.iter().any(|p|p=="this"){return Err("invalid class parameter".into())}
            let body=self.capture('{','}')?;
            if method=="constructor"{
                if constructor.is_some(){return Err("duplicate constructor".into())}
                if inherited.is_some(){return Err("derived constructors and super are not supported".into())}
                constructor=Some(self.register_function(params,body)?);
            }else{
                let id=self.register_function(params,body)?;
                self.vm.define_hidden(proto,method,Val::Function(id))?;
            }
        }
        let id=if let Some(id)=constructor{id}else if let Some(base)=inherited{
            let id=self.register_function(vec![],vec![Token::End])?;
            // A default derived constructor delegates to the base body and scope.
            self.vm.functions.insert(id.clone(),base);id
        }else{self.register_function(vec![],vec![Token::End])?};
        self.vm.functions.get_mut(&id).ok_or("unknown constructor")?.prototype=Some(proto);
        self.vm.define_hidden(proto,"constructor".into(),Val::Function(id.clone()))?;
        self.assign(name,Val::Function(id),true)
    }
    fn statement(&mut self)->R<()>{
        if self.eat(';'){return Ok(())}
        if matches!(self.peek(),Token::P('('|'!'|'~'))||matches!(self.peek(),Token::Id(s) if s=="void"){
            self.expr(0,0)?;
            if self.peek()!=&Token::End{self.expect(';')?;}
            return Ok(())
        }
        let head=self.id()?;
        if head=="class"{self.class_statement()?;return Ok(())}
        else if head=="try"{self.try_statement()?;return Ok(())}
        else if head=="throw"{let value=self.expr(0,0)?;if self.peek()!=&Token::End{self.expect(';')?;}return self.raise(value)}
        else if head=="await"{return Err("await requires an async function".into())}
        else if head=="function"||head=="async"{
            let async_fn=head=="async";
            if async_fn&&self.id()? !="function"{return Err("only async function declarations are supported".into())}
            let name=self.id()?;self.expect('(')?;let mut params=vec![];
            if !self.eat(')'){loop{if params.len()>=16{return Err("parameter limit".into())}params.push(self.id()?);if self.eat(')'){break}self.expect(',')?;}}
            let body=self.capture('{','}')?;if self.vm.functions.len()>=64&&!self.vm.functions.contains_key(&name){return Err("function limit".into())}
            if name.starts_with("$callback"){return Err("reserved function name".into())}
            if self.locals.is_some(){let id=self.register_function(params,body)?;self.vm.functions.get_mut(&id).ok_or("unknown function")?.async_fn=async_fn;self.assign(name,Val::Function(id),true)?;}
            else{self.vm.functions.insert(name,Function{params:Arc::new(params),body:Arc::new(body),environment:None,arrow:false,prototype:None,async_fn});}return Ok(())
        }else if head=="for"{
            let (init,test,update)=self.for_parts()?;let body=Arc::new(self.capture('{','}')?);let test=Arc::new(test);let update=Arc::new(update);
            self.block(init)?;
            while test.len()==1||self.condition(test.clone())?{
                self.tick()?;let flow=self.loop_body(body.clone())?;if self.returned.is_some()||flow==Flow::Break{break}
                self.block(update.clone())?;
            }return Ok(())
        }else if head=="break"||head=="continue"{
            if self.loop_depth==0{return Err("loop control outside loop".into())}
            if self.peek()!=&Token::End{self.expect(';')?;}
            self.flow=if head=="break"{Flow::Break}else{Flow::Continue};return Ok(())
        }else if head=="queueMicrotask"{
            self.expect('(')?;let name=self.callback()?;self.expect(')')?;
            if !self.vm.functions.contains_key(&name)||self.vm.microtasks.len()>=32{return Err("microtask limit or unsupported callback".into())}
            self.vm.enqueue(Microtask::Callback(name))?;
        }else if head=="setTimeout"{
            self.expect('(')?;let name=self.callback()?;self.expect(',')?;let delay=self.expr(0,0)?.number()?;self.expect(')')?;
            if !self.vm.functions.contains_key(&name)||!delay.is_finite()||self.vm.timers.len()>=8||self.vm.timer_count>=32{return Err("timer limit or unsupported callback".into())}
            self.vm.timer_count+=1;self.vm.timers.push((Instant::now()+Duration::from_millis(delay.clamp(50.,30000.) as u64),name));
        }else if head=="if"||head=="while"{
            let test=self.capture('(',')')?;let body=self.capture('{','}')?;
            let alternative=if head=="if"&&self.peek()==&Token::Id("else".into()){self.next();Some(self.capture('{','}')?)}else{None};
            if head=="if"{if self.condition(test)?{self.block(body)?;}else if let Some(b)=alternative{self.block(b)?;}}
            else{let test=Arc::new(test);let body=Arc::new(body);while self.condition(test.clone())?{self.tick()?;let flow=self.loop_body(body.clone())?;if self.returned.is_some()||flow==Flow::Break{break}}}
            return Ok(())
        }else if head=="return"{
            if !self.in_function{return Err("return outside function".into())}let val=if self.peek()==&Token::P(';')||self.peek()==&Token::End{Val::Undefined}else{self.expr(0,0)?};self.eat(';');self.returned=Some(val);return Ok(())
        }else if matches!(head.as_str(),"let"|"const"|"var"){
            loop{let name=self.id()?;let v=if self.eat('='){self.expr(0,0)?}else{Val::Undefined};self.assign(name,v,true)?;if !self.eat(','){break}}
        }else if head=="console"{
            if self.property()? != "log"{return Err("unsupported console API".into())}
            self.expect('(')?;let text=self.expr(0,0)?.text();self.expect(')')?;
            if self.vm.log.len()<32{self.vm.log.push(text.chars().take(500).collect());}
        }else if head=="document"&&self.ts.get(self.pos+1)==Some(&Token::Id("addEventListener".into())){
            self.property()?;self.expect('(')?;let event=self.expr(0,0)?.text();self.expect(',')?;let name=self.callback()?;self.expect(')')?;
            if event!="DOMContentLoaded"{return Err("unsupported document event".into())}
            if !self.vm.functions.contains_key(&name){return Err("unknown event callback".into())}
            if self.vm.loading&&self.vm.ready_callbacks.len()<16{self.vm.ready_callbacks.push(name);}
            else if self.vm.loading{return Err("ready callback limit".into())}
            // Standalone interpreter calls retain the existing immediate-event behavior.
            else{self.call_function(&name,vec![])?;}
        }else if head=="document"&&self.ts.get(self.pos+1)==Some(&Token::Id("title".into())){
            self.property()?;self.expect('=')?;let v=self.expr(0,0)?.text();
            self.dom.set_title(&v)?;
        }else if head=="fetch"&&self.peek()==&Token::P('('){
            self.pos-=1;self.expr(0,0)?;
        }else if self.peek()==&Token::P('('){
            self.pos-=1;self.expr(0,0)?;
        }else if matches!(self.peek(),Token::P('.'|'['))&&matches!(self.lookup(&head),Ok(Val::Array(_)|Val::Object(_)|Val::Function(_))){
            self.collection_statement(&head)?;
        }else if matches!(head.as_str(),"Promise"|"Object"|"Array"|"JSON")||self.peek()==&Token::P('.')&&matches!(self.lookup(&head),Ok(Val::Promise(_)|Val::Response(_)|Val::Headers(_)|Val::Storage(_))){
            self.pos-=1;self.expr(0,0)?;
        }else if head=="document"||self.peek()==&Token::P('.'){
            let v=if head=="document"{self.document(0)?}else{self.lookup(&head)?};
            let Val::Node(i)=v else{return Err("element not found".into())};
            let key=self.property()?;
            if key=="setAttribute"||key=="removeAttribute"{
                let a=self.args(0)?;let k=a.first().ok_or("attribute expected")?.text().to_ascii_lowercase();
                if k.len()>128||!k.bytes().all(|c|c.is_ascii_alphanumeric()||matches!(c,b'-'|b'_'))||!(matches!(k.as_str(),"id"|"class"|"title"|"value"|"hidden"|"disabled"|"style")||k.starts_with("data-")||k.starts_with("aria-"))||self.dom.tag(i).is_empty()||i==0{return Err("attribute not supported".into())}
                if key=="removeAttribute"{self.dom.remove_attr(i,&k)}else{let v=a.get(1).ok_or("value expected")?.text();if v.len()>4096||self.dom.nodes[i].attrs.len()>=128&&self.dom.nodes[i].attr(&k).is_none(){return Err("attribute limit".into())}self.dom.set_attr(i,&k,&v);}
            }else if matches!(key.as_str(),"remove"|"removeChild"|"appendChild"|"insertBefore"){
                let args=self.args(0)?;self.method(Val::Node(i),&key,args)?;
            }else if key=="addEventListener"{
                self.expect('(')?;let event=self.expr(0,0)?.text();self.expect(',')?;let name=self.callback()?;self.expect(')')?;
                if event!="click"||!self.vm.functions.contains_key(&name){return Err("only named click listeners supported".into())}
                self.dom.set_attr(i,"onclick",&format!("{name}();"));
            }else if key=="classList"{
                let method=self.property()?;let args=self.args(0)?;let class=args.first().ok_or("class expected")?.text();if class.is_empty()||class.len()>128||class.contains(char::is_whitespace){return Err("invalid class".into())}
                let mut classes:Vec<String>=self.dom.nodes[i].attr("class").unwrap_or("").split_whitespace().map(str::to_owned).collect();
                match method.as_str(){"add"=>if !classes.contains(&class){classes.push(class)},"remove"=>classes.retain(|c|c!=&class),"toggle"=>if classes.contains(&class){classes.retain(|c|c!=&class)}else{classes.push(class)},_=>return Err("unsupported classList method".into())}
                let joined=classes.join(" ");if joined.len()>4096{return Err("class limit".into())}self.dom.set_attr(i,"class",&joined);
            }else if key=="style"{
                let name=self.property()?;self.expect('=')?;let value=self.expr(0,0)?.text();
                let prop=match name.as_str(){"color"=>"color","backgroundColor"=>"background-color","fontSize"=>"font-size","display"=>"display","textAlign"=>"text-align","fontWeight"=>"font-weight",_=>return Err("unsupported style property".into())};
                if value.len()>128||value.contains(';')||value.contains('{')||value.contains('}'){return Err("invalid style value".into())}
                let old=self.dom.nodes[i].attr("style").unwrap_or("");let s=format!("{old};{prop}:{value};");if s.len()>4096{return Err("style limit".into())}self.dom.set_attr(i,"style",&s);
            }else{self.expect('=')?;let v=self.expr(0,0)?;self.set_node(i,key,v)?;}
        }else{
            if self.eat('+'){self.expect('+')?;let v=self.lookup(&head)?.number()?;self.assign(head,Val::Num(v+1.),false)?;}
            else if self.eat('-'){self.expect('-')?;let v=self.lookup(&head)?.number()?;self.assign(head,Val::Num(v-1.),false)?;}
            else if let Token::Op(op)=self.peek().clone(){if !matches!(op.as_str(),"+="|"-="|"*="|"/="|"%="|"&="|"|="|"^="|"<<="|">>="|">>>="){return Err("assignment expected".into())}self.next();let lhs=self.lookup(&head)?;let rhs=self.expr(0,0)?;let v=Self::binary(&op[..op.len()-1],lhs,rhs)?;self.assign(head,v,false)?;}
            else{self.expect('=')?;let v=self.expr(0,0)?;self.assign(head,v,false)?;}
        }
        if self.peek()!=&Token::End{self.expect(';')?;}Ok(())
    }
}
impl Runtime{
    fn array(&self,id:usize)->R<&Vec<Val>>{self.arrays.get(&id).map(Arc::as_ref).ok_or("invalid array reference".into())}
    fn object(&self,id:usize)->R<&HashMap<String,Val>>{self.objects.get(&id).map(Arc::as_ref).ok_or("invalid object reference".into())}
    fn new_array(&mut self,values:Vec<Val>)->R<Val>{
        if self.arrays.len()+self.objects.len()>=512||values.len()>128{return Err("heap or array limit".into())}
        let id=self.next_heap;self.next_heap=id.checked_add(1).ok_or("heap ID limit")?;self.arrays.insert(id,Arc::new(values));Ok(Val::Array(id))
    }
    fn new_object(&mut self,values:HashMap<String,Val>)->R<Val>{
        if self.arrays.len()+self.objects.len()>=512||values.len()>128||values.keys().any(|k|k.len()>1024){return Err("heap or object limit".into())}
        let id=self.next_heap;self.next_heap=id.checked_add(1).ok_or("heap ID limit")?;self.objects.insert(id,Arc::new(values));Ok(Val::Object(id))
    }
    fn array_mut(&mut self,id:usize)->R<&mut Vec<Val>>{self.arrays.get_mut(&id).map(Arc::make_mut).ok_or("invalid array reference".into())}
    fn object_mut(&mut self,id:usize)->R<&mut HashMap<String,Val>>{self.objects.get_mut(&id).map(Arc::make_mut).ok_or("invalid object reference".into())}
    // Dense array subset: canonical indices only. Do not silently create sparse arrays.
    fn array_index(key:&str)->Option<usize>{
        let n=key.parse::<usize>().ok()?;if n.to_string()==key{Some(n)}else{None}
    }
    fn prototype_argument(&self,v:&Val)->R<Option<usize>>{
        match v{Val::Null=>Ok(None),Val::Object(id)=>{self.object(*id)?;Ok(Some(*id))},_=>Err("prototype must be object or null".into())}
    }
    fn set_prototype(&mut self,id:usize,parent:Option<usize>)->R<()>{
        self.object(id)?;
        let mut at=parent;let mut depth=0;
        while let Some(p)=at{
            self.object(p)?;
            if p==id||depth>=32{return Err("prototype cycle or depth limit".into())}
            at=self.prototypes.get(&p).copied();depth+=1;
        }
        if let Some(p)=parent{self.prototypes.insert(id,p);}else{self.prototypes.remove(&id);}Ok(())
    }
    fn property_value(&self,id:usize,key:&str)->R<Option<Val>>{
        let mut at=Some(id);
        for _ in 0..33{
            let Some(i)=at else{return Ok(None)};
            if let Some(v)=self.object(i)?.get(key){return Ok(Some(v.clone()))}
            at=self.prototypes.get(&i).copied();
        }
        if at.is_none(){Ok(None)}else{Err("prototype depth limit".into())}
    }
    fn enumerable(&self,id:usize,key:&str)->bool{!self.nonenumerable.get(&id).is_some_and(|keys|keys.contains(key))}
    fn define_hidden(&mut self,id:usize,key:String,value:Val)->R<()>{
        self.collection_set(&Val::Object(id),&key,value)?;
        self.nonenumerable.entry(id).or_default().insert(key);Ok(())
    }
    fn instance_of(&self,value:&Val,constructor:&Val)->R<bool>{
        let Val::Function(name)=constructor else{return Err("instanceof requires class".into())};
        let proto=self.functions.get(name).and_then(|f|f.prototype).ok_or("instanceof requires class")?;
        let Val::Object(id)=value else{return Ok(false)};
        let mut at=self.prototypes.get(id).copied();
        for _ in 0..32{let Some(i)=at else{return Ok(false)};if i==proto{return Ok(true)}at=self.prototypes.get(&i).copied();}
        if at.is_none(){Ok(false)}else{Err("prototype depth limit".into())}
    }
    fn collection_get(&self,v:&Val,key:&str)->R<Val>{
        match v{
            Val::Array(id)=>{let a=self.array(*id)?;if key=="length"{Ok(Val::Num(a.len() as f64))}else{Ok(Self::array_index(key).and_then(|i|a.get(i)).cloned().unwrap_or(Val::Undefined))}},
            Val::Object(id)=>Ok(self.property_value(*id,key)?.unwrap_or(Val::Undefined)),
            Val::Function(name) if key=="prototype"=>Ok(self.functions.get(name).and_then(|f|f.prototype).map(Val::Object).unwrap_or(Val::Undefined)),
            _=>Err("collection expected".into())
        }
    }
    fn collection_set(&mut self,v:&Val,key:&str,value:Val)->R<()>{
        match v{
            Val::Array(id)=>{
                let a=self.array_mut(*id)?;
                if key=="length"{
                    let n=value.number()?;if !n.is_finite()||n<0.||n.fract()!=0.||n>a.len() as f64{return Err("only array length truncation is supported".into())}
                    a.truncate(n as usize);
                }else{
                    let i=Self::array_index(key).ok_or("unsupported array property")?;
                    if i>=128||i>a.len(){return Err("sparse array or array limit".into())}
                    if i==a.len(){a.push(value)}else{a[i]=value}
                }Ok(())
            },
            Val::Object(id)=>{
                let o=self.object_mut(*id)?;
                if key.len()>1024||o.len()>=128&&!o.contains_key(key){return Err("object property limit".into())}
                o.insert(key.into(),value);Ok(())
            },_=>Err("collection expected".into())
        }
    }
    fn enqueue(&mut self,task:Microtask)->R<()>{
        if self.microtasks.len()>=32{return Err("microtask queue limit".into())}
        self.microtasks.push_back(task);Ok(())
    }
    fn new_promise(&mut self)->R<usize>{
        if self.promises.len()>=128{return Err("document Promise limit".into())}
        let id=self.next_promise;self.next_promise=id.checked_add(1).ok_or("Promise ID limit")?;self.promises.insert(id,PromiseRecord::default());Ok(id)
    }
    fn attach_reaction(&mut self,id:usize,reaction:Reaction)->R<()>{
        let p=self.promises.get_mut(&id).ok_or("invalid Promise")?;
        if let Some(value)=p.result.clone(){self.enqueue(Microtask::Reaction(reaction,value))}
        else{if p.waiting.len()>=32{return Err("Promise listener limit".into())}p.waiting.push(reaction);Ok(())}
    }
    fn settle_promise(&mut self,id:usize,value:Result<Val,Val>)->R<()>{
        let p=self.promises.get_mut(&id).ok_or("invalid Promise")?;
        if p.result.is_some(){return Err("Promise already settled".into())}
        p.result=Some(value.clone());p.aggregate=None;
        let waiting=std::mem::take(&mut p.waiting);
        for reaction in waiting{self.enqueue(Microtask::Reaction(reaction,value.clone()))?;}Ok(())
    }
    fn resolve_promise(&mut self,id:usize,value:Val)->R<()>{
        if let Val::Promise(source)=value{
            if source==id{return self.settle_promise(id,Err(Val::Text("Promise cycle".into())))}
            self.attach_reaction(source,Reaction::Then{target:id,fulfilled:None,rejected:None})
        }else{self.settle_promise(id,Ok(value))}
    }
    fn aggregate_promise(&mut self,mode:AggregateMode,items:Vec<Val>)->R<Val>{
        // Limit fan-out independently of the general dense array limit.
        if items.len()>16{return Err("Promise aggregate item limit".into())}
        let target=self.new_promise()?;
        if items.is_empty(){
            if mode!=AggregateMode::Race{let empty=self.new_array(vec![])?;self.settle_promise(target,Ok(empty))?;}
            return Ok(Val::Promise(target))
        }
        self.promises.get_mut(&target).ok_or("invalid Promise")?.aggregate=Some(Aggregate{mode,remaining:items.len(),values:vec![None;items.len()]});
        for (index,item) in items.into_iter().enumerate(){
            let reaction=Reaction::Aggregate{target,index};
            if let Val::Promise(source)=item{self.attach_reaction(source,reaction)?;}
            else{self.enqueue(Microtask::Reaction(reaction,Ok(item)))?;}
        }
        Ok(Val::Promise(target))
    }
    fn aggregate_result(&mut self,target:usize,index:usize,result:Result<Val,Val>)->R<()>{
        let p=self.promises.get(&target).ok_or("invalid Promise")?;
        if p.result.is_some(){return Ok(())}
        let mode=p.aggregate.as_ref().ok_or("missing Promise aggregate")?.mode;
        if mode==AggregateMode::Race||mode==AggregateMode::All&&result.is_err(){return self.settle_promise(target,result)}
        let value=match (mode,result){
            (AggregateMode::All,Ok(v))=>v,
            (AggregateMode::AllSettled,r)=>{
                let mut o=HashMap::new();
                match r{Ok(v)=>{o.insert("status".into(),Val::Text("fulfilled".into()));o.insert("value".into(),v);},
                    Err(v)=>{o.insert("status".into(),Val::Text("rejected".into()));o.insert("reason".into(),v);}}
                self.new_object(o)?
            },
            _=>return Err("invalid aggregate state".into())
        };
        let aggregate=self.promises.get_mut(&target).and_then(|p|p.aggregate.as_mut()).ok_or("missing Promise aggregate")?;
        let slot=aggregate.values.get_mut(index).ok_or("invalid aggregate index")?;
        if slot.is_some(){return Err("duplicate Promise aggregate result".into())}
        *slot=Some(value);aggregate.remaining-=1;
        if aggregate.remaining==0{
            let values=aggregate.values.iter().map(|v|v.clone().ok_or("missing Promise result")).collect::<Result<Vec<_>,_>>()?;
            let array=self.new_array(values)?;self.settle_promise(target,Ok(array))?;
        }Ok(())
    }
    pub fn enable_storage(&mut self,context:storage::Context){self.storage_context=Some(context);}
    pub fn disable_storage(&mut self){self.storage_context=None;self.storage_areas=Default::default();}
    pub fn enable_fetch(&mut self){self.fetch_enabled=true;}
    pub fn take_fetch_requests(&mut self)->Vec<FetchRequest>{std::mem::take(&mut self.fetch_queue)}
    pub fn has_fetch_work(&self)->bool{!self.fetch_pending.is_empty()}
    pub fn complete_fetch(&mut self,dom:&mut Dom,id:usize,result:Result<FetchResponse,String>)->bool{
        let Some(pos)=self.fetch_pending.iter().position(|&p|p==id)else{return false};
        self.fetch_pending.remove(pos);
        let mut state=self.clone();let mut staged=dom.clone();state.fuel=4096;
        let context=state.storage_context.clone();
        let completed=(||->R<()>{
            let mut storage=context.as_ref().map(storage::Context::lock).transpose()?;
            if let Some(tx)=&storage{state.storage_areas=tx.snapshot();}
            let value=match result{
                Ok(mut r) if r.body.len()<=fetch_policy::BODY_LIMIT&&r.url.len()<=8192&&state.responses.len()<4=>{
                    fetch_policy::sanitize_response_headers(&mut r.headers);
                    let n=state.responses.len();state.responses.push(ResponseRecord{data:Arc::new(r),used:false});Ok(Val::Response(n))
                },
                Ok(_)=>Err(Val::Text("Fetch response limit".into())),
                Err(e)=>Err(Val::Text(e.chars().take(512).collect()))
            };
            state.settle_promise(id,value)?;
            let mut p=Parser{ts:Arc::new(vec![Token::End]),pos:0,dom:&mut staged,vm:&mut state,locals:None,returned:None,depth:0,loop_depth:0,flow:Flow::Normal,in_function:false};
            Self::drain_microtasks(&mut p)?;
            if let Some(tx)=&mut storage{tx.commit(&state.storage_areas)?;}
            state.storage_areas=Default::default();
            Ok(())
        })();
        match completed{
            Ok(())=>{state.collect_garbage(&staged);state.executed+=1;state.last_error=None;*self=state;*dom=staged;}
            Err(e)=>{
                // A failing callback must not commit partial DOM, heap or new requests.
                self.skipped+=1;self.last_error=Some(e.clone());
                if let Some(p)=self.promises.get_mut(&id){p.result=Some(Err(Val::Text(e)));p.waiting.clear();p.aggregate=None;}
            }
        }
        true
    }
    fn drain_microtasks(p:&mut Parser<'_>)->R<()>{
        // Same bounded FIFO checkpoint for scripts and network completions.
        let mut drained=0;
        while let Some(task)=p.vm.microtasks.pop_front(){
            drained+=1;if drained>32{return Err("microtask checkpoint limit".into())}
            match task{
                Microtask::Callback(name)=>{p.call_function(&name,vec![])?;},
                Microtask::Reaction(reaction,value)=>match reaction{
                    Reaction::Then{target,fulfilled,rejected}=>{
                        let handler=if value.is_ok(){fulfilled}else{rejected};
                        if let Some(name)=handler{
                            let input=match value{Ok(v)|Err(v)=>v};
                            // Interpreter errors preserve transaction rollback semantics.
                            match p.call_function(&name,vec![input]){
                                Ok(result)=>p.vm.resolve_promise(target,result)?,
                                Err(e)=>if let Some(value)=p.vm.thrown.take(){p.vm.settle_promise(target,Err(value))?;}else{return Err(e)}
                            }
                        }else{p.vm.settle_promise(target,value)?;}
                    },
                    Reaction::Finally{target,callback}=>{
                        let result=match p.call_function(&callback,vec![]){
                            Ok(v)=>v,
                            Err(e)=>{if let Some(value)=p.vm.thrown.take(){p.vm.settle_promise(target,Err(value))?;continue}else{return Err(e)}}
                        };
                        if let Val::Promise(source)=result{
                            if source==target{p.vm.settle_promise(target,Err(Val::Text("Promise cycle".into())))?;}
                            else{p.vm.attach_reaction(source,Reaction::Preserve{target,original:value})?;}
                        }else{p.vm.settle_promise(target,value)?;}
                    },
                    Reaction::Preserve{target,original}=>{
                        p.vm.settle_promise(target,if value.is_err(){value}else{original})?;
                    },
                    Reaction::Aggregate{target,index}=>p.vm.aggregate_result(target,index,value)?,
                    Reaction::Resume(frame)=>p.resume_async(frame,Some(value))?
                }
            }
        }
        Ok(())
    }
    pub fn run(&mut self,dom:&mut Dom,source:&str)->R<()>{
        let ts=lex(source)?;
        let mut staged=dom.clone();let mut state=self.clone();state.fuel=4096;
        let context=state.storage_context.clone();
        let mut storage=context.as_ref().map(storage::Context::lock).transpose()?;
        if let Some(tx)=&storage{state.storage_areas=tx.snapshot();}
        let mut p=Parser{ts:ts.into(),pos:0,dom:&mut staged,vm:&mut state,locals:None,returned:None,depth:0,loop_depth:0,flow:Flow::Normal,in_function:false};p.program()?;
        Self::drain_microtasks(&mut p)?;
        state.collect_garbage(&staged);
        if let Some(tx)=&mut storage{tx.commit(&state.storage_areas)?;}
        state.storage_areas=Default::default();
        state.executed+=1;*dom=staged;*self=state;Ok(())
    }
    pub fn next_timer(&self)->Option<Instant>{self.timers.iter().map(|(at,_)|*at).min()}
    pub fn poll_timer(&mut self,dom:&mut Dom)->bool{
        let now=Instant::now();let Some(i)=self.timers.iter().position(|(at,_)|*at<=now)else{return false};
        let (_,name)=self.timers.remove(i);self.execute(dom,&format!("{name}();"));true
    }
    pub fn begin_loading(&mut self){self.loading=true;self.ready_callbacks.clear();}
    pub fn finish_loading(&mut self,dom:&mut Dom){self.loading=false;while !self.ready_callbacks.is_empty(){let callback=self.ready_callbacks.remove(0);self.execute(dom,&format!("{callback}();"));}}
    pub fn inline_scripts(&mut self,dom:&mut Dom){
        self.begin_loading();
        let scripts:Vec<String>=dom.nodes.iter().enumerate().filter(|(i,n)|dom.tag(*i)=="script"&&n.attr("src").is_none()&&matches!(n.attr("type").unwrap_or(""),""|"text/javascript"|"application/javascript")).take(8).map(|(i,_)|dom.text_content(i)).collect();
        for code in scripts{self.execute(dom,&code);}
        self.finish_loading(dom);
    }
    pub fn note_script_failure(&mut self,reason:&str){
        self.skipped+=1;
        if self.script_errors.len()<16{self.script_errors.push(reason.chars().take(240).collect());}
        self.last_error=Some(reason.chars().take(240).collect());
    }
    pub fn execute(&mut self,dom:&mut Dom,code:&str){
        if let Err(e)=self.run(dom,code){
            let reason=if e.starts_with("JavaScript throw:"){"uncaught JavaScript exception"}else{e.as_str()};
            self.note_script_failure(&format!("{} bytes: {reason}",code.len()));
        }else{self.last_error=None;}
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test] fn math_dom_and_style(){let mut d=Dom::parse("<title>Old</title><p id='out'>old</p>");let mut vm=Runtime::default();vm.run(&mut d,"let n = 2 + 3 * 4; const el = document.getElementById('out'); el.textContent = 'Answer: ' + n; el.style.color = 'red'; document.title = 'New';").unwrap();assert_eq!(d.title(),"New");let blocks=super::super::layout(&d,&[]);assert_eq!(blocks[0].text,"Answer: 14");assert_eq!(blocks[0].style.color,Some([255,0,0]));}
    #[test] fn rejects_without_mutation(){let mut d=Dom::parse("<p id='x'>old</p>");let mut vm=Runtime::default();assert!(vm.run(&mut d,"document.getElementById('x').textContent = 'new'; fetch('https://example.com');").is_err());assert_eq!(super::super::layout(&d,&[])[0].text,"old");}
    #[test] fn functions_loops_objects(){
        let mut d=Dom::parse("<body><p id='x'>old</p></body>");let mut vm=Runtime::default();
        vm.run(&mut d,"function twice(x){return x*2;} let a=[2,4,6];let o={name:'ok'};let i=0;let sum=0;while(i<a.length){sum=sum+twice(a[i]);i=i+1;}if(sum===24){document.getElementById('x').textContent=o.name+': '+sum;}else{document.getElementById('x').textContent='fail';}").unwrap();
        assert_eq!(super::super::layout(&d,&[])[0].text,"ok: 24");
    }
    #[test] fn dom_create_and_event(){
        let mut d=Dom::parse("<body><button id='b'>Go</button></body>");let mut vm=Runtime::default();
        vm.run(&mut d,"function click(){let p=document.createElement('p');p.textContent='new';document.body.appendChild(p);}let b=document.getElementById('b');b.addEventListener('click',click);").unwrap();
        assert_eq!(d.nodes.iter().find(|n|n.attr("id")==Some("b")).unwrap().attr("onclick"),Some("click();"));
        vm.run(&mut d,"click();").unwrap();assert_eq!(super::super::layout(&d,&[]).last().unwrap().text,"new");
    }
    #[test] fn fuel_rolls_back(){
        let mut d=Dom::parse("<p id='x'>old</p>");let mut vm=Runtime::default();assert!(vm.run(&mut d,"let i=0;while(true){i=i+1;}").is_err());assert!(vm.vars.is_empty());
    }
    #[test] fn for_and_selector_all(){
        let mut d=Dom::parse("<p class='x'>A</p><p class='x'>B</p><p id='out'>0</p>");let mut vm=Runtime::default();
        vm.run(&mut d,"let sum=0;for(let i=0;i<4;i++){sum=sum+i;}let n=document.querySelectorAll('.x').length;document.getElementById('out').textContent=sum+n;").unwrap();
        assert_eq!(super::super::layout(&d,&[]).last().unwrap().text,"8");
    }
    #[test] fn timer_callback(){
        let mut d=Dom::parse("<p id='x'>old</p>");let mut vm=Runtime::default();
        vm.run(&mut d,"function done(){document.getElementById('x').textContent='done';}setTimeout(done,100);").unwrap();
        vm.timers[0].0=Instant::now();assert!(vm.poll_timer(&mut d));assert_eq!(super::super::layout(&d,&[])[0].text,"done");assert!(!vm.poll_timer(&mut d));
    }
    #[test] fn math_and_cast(){let mut d=Dom::parse("<p id='x'>old</p>");let mut vm=Runtime::default();vm.run(&mut d,"let x=Math.sqrt(81);let p=document.getElementById('x');p.textContent=p.getAttribute('id')+String(x);").unwrap();assert_eq!(super::super::layout(&d,&[])[0].text,"x9");}
    #[test] fn ready_and_methods(){
        let mut d=Dom::parse("<html><body><p id='x' data-test='1'>old</p></body></html>");let mut vm=Runtime::default();
        vm.run(&mut d,"let a=' A,B ',b=a.trim().toLowerCase().split(',');document.addEventListener('DOMContentLoaded',function(){let p=document.querySelector('p[data-test]');p.setAttribute('title','ok');p.textContent=b.join('-');});").unwrap();assert_eq!(super::super::layout(&d,&[])[0].text,"a-b");
    }
    #[test] fn logical_operators_and_ternary(){
        let mut d=Dom::parse("<p id='out'>old</p>");let mut vm=Runtime::default();
        vm.run(&mut d,"let n=0;function touch(){n+=1;return 9;}let a=false&&touch();let b=true||touch();let c=null??touch();let d=true?'ok':touch();let e=false?touch():'yes';let f=1<2===true;document.getElementById('out').textContent=d+' '+e+' '+n+' '+c+' '+f;").unwrap();
        assert_eq!(super::super::layout(&d,&[])[0].text,"ok yes 1 9 true");
        assert!(vm.run(&mut d,"let z=true||(;").is_err());
    }
    #[test] fn undefined_and_coercion(){
        let mut d=Dom::parse("<p id='out'>old</p>");let mut vm=Runtime::default();
        vm.run(&mut d,"let a;let b={};let c=typeof missing;let n=2;n*=3;document.getElementById('out').textContent=typeof a+' '+typeof b.x+' '+c+' '+(a==null)+' '+(a===null)+' '+(2=='2')+' '+n;").unwrap();
        assert_eq!(super::super::layout(&d,&[])[0].text,"undefined undefined undefined true false true 6");
    }
    #[test] fn json_and_collections(){
        let mut d=Dom::parse("<p id='out'>old</p>");let mut vm=Runtime::default();
        vm.run(&mut d,r#"let o=JSON.parse('{"a":[2,4,6],"b":true}');let keys=Object.keys(o);let part=o.a.slice(1);let ok=Array.isArray(part)&&part.includes(6);document.getElementById('out').textContent=keys.join(',')+' '+JSON.stringify(part)+' '+ok;"#).unwrap();
        assert_eq!(super::super::layout(&d,&[])[0].text,"a,b [4,6] true");
        assert!(vm.run(&mut d,"document.getElementById('out').textContent='changed';let invalid=JSON.parse('[1,]');").is_err());
        assert_eq!(super::super::layout(&d,&[])[0].text,"a,b [4,6] true");
    }
    #[test] fn ready_after_all_scripts(){
        let mut d=Dom::parse("<p id='out'>old</p><script>document.addEventListener('DOMContentLoaded',function(){document.getElementById('out').textContent=late;});</script><script>let late='ready';</script>");
        let mut vm=Runtime::default();vm.inline_scripts(&mut d);assert_eq!(super::super::layout(&d,&[])[0].text,"ready");assert_eq!(vm.skipped,0);
    }
    #[test] fn nested_loop_control(){
        let mut d=Dom::parse("<p id='out'>old</p>");let mut vm=Runtime::default();
        vm.run(&mut d,"let n=0;for(let i=0;i<6;i++){if(i===1){continue;}if(i===4){break;}let k=0;while(k<3){k++;if(k===2){break;}n+=i;}}document.getElementById('out').textContent=n;").unwrap();
        assert_eq!(d.text_content(1),"5");
        assert!(vm.run(&mut d,"break;").is_err());
        assert!(vm.run(&mut d,"function invalid(){continue;}while(true){invalid();}").is_err());
    }
    #[test] fn microtask_order_and_rollback(){
        let mut d=Dom::parse("<p id='out'>old</p>");let mut vm=Runtime::default();
        vm.run(&mut d,"let order='A';function second(){order=order+'C';}queueMicrotask(function(){order=order+'B';queueMicrotask(second);});order=order+'0';").unwrap();
        assert_eq!(vm.vars.get("order"),Some(&Val::Text("A0BC".into())));
        assert!(vm.run(&mut d,"function repeat(){queueMicrotask(repeat);}queueMicrotask(repeat);order='changed';").is_err());
        assert_eq!(vm.vars.get("order"),Some(&Val::Text("A0BC".into())));
        assert!(vm.microtasks.is_empty());
    }
    #[test] fn dom_move_remove_and_order(){
        let mut d=Dom::parse("<body><section id='a'><p id='x'>X</p></section><section id='b'><p id='y'>Y</p></section></body>");let mut vm=Runtime::default();
        vm.run(&mut d,"let a=document.getElementById('a'),b=document.getElementById('b'),x=document.getElementById('x');b.appendChild(x);let list=document.querySelectorAll('p');let first=list[0].id;let count=b.childElementCount;let has=b.contains(x);").unwrap();
        assert_eq!(vm.vars.get("first"),Some(&Val::Text("y".into())));assert_eq!(vm.vars.get("count"),Some(&Val::Num(2.)));assert_eq!(vm.vars.get("has"),Some(&Val::Bool(true)));
        assert!(vm.run(&mut d,"x.appendChild(b);").is_err());
        vm.run(&mut d,"b.removeChild(x);let detached=x.isConnected;let missing=document.getElementById('x');let outer=document.createElement('div');let inner=document.createElement('span');inner.textContent='new';outer.appendChild(inner);a.appendChild(outer);").unwrap();
        assert_eq!(vm.vars.get("detached"),Some(&Val::Bool(false)));assert_eq!(vm.vars.get("missing"),Some(&Val::Null));assert!(super::super::layout(&d,&[]).iter().any(|b|b.text=="new"));
    }
    #[test] fn promise_order_and_chain(){
        let mut d=Dom::parse("<p id='out'>old</p>");let mut vm=Runtime::default();
        vm.run(&mut d,"let order='A';let p=Promise.resolve(2);let chain=p.then(function(x){order=order+'B';return x*3;}).then(function(x){order=order+x;});queueMicrotask(function(){order=order+'M';});order=order+'0';").unwrap();
        assert_eq!(vm.vars.get("order"),Some(&Val::Text("A0BM6".into())));
        assert!(vm.microtasks.is_empty());
        vm.run(&mut d,"p.then(function(x){order=order+x;});").unwrap();
        assert_eq!(vm.vars.get("order"),Some(&Val::Text("A0BM62".into())));
    }
    #[test] fn promise_rejection_and_adoption(){
        let mut d=Dom::parse("<p id='out'>old</p>");let mut vm=Runtime::default();
        vm.run(&mut d,"let out='';Promise.reject('bad').then(null).catch(function(e){out=e;return Promise.resolve(7);}).then(function(x){out=out+x;});").unwrap();
        assert_eq!(vm.vars.get("out"),Some(&Val::Text("bad7".into())));
        vm.run(&mut d,"let a=Promise.resolve(1);let b=Promise.resolve(a);let same=a===b;").unwrap();
        assert_eq!(vm.vars.get("same"),Some(&Val::Bool(true)));
    }
    #[test] fn promise_rollback_and_limit(){
        let mut d=Dom::parse("<p id='out'>old</p>");let mut vm=Runtime::default();
        assert!(vm.run(&mut d,"Promise.resolve(1).then(function(x){document.getElementById('out').textContent=x;missing();});").is_err());
        assert_eq!(d.text_content(1),"old");assert!(vm.promises.is_empty());assert!(vm.microtasks.is_empty());
        assert!(vm.run(&mut d,"for(let i=0;i<129;i++){let p=Promise.resolve(i);}").is_err());
        assert!(vm.promises.is_empty());
    }
    #[test] fn arrows_and_array_callbacks(){
        let mut d=Dom::parse("<p id='out'>old</p>");let mut vm=Runtime::default();
        vm.run(&mut d,"let values=[1,2,3,4];let doubled=values.map(x=>x*2);let selected=doubled.filter(x=>x>4);let sum=selected.reduce((a,b)=>a+b,0);let any=values.some(x=>x===4);let all=values.every(x=>x>0);document.getElementById('out').textContent=sum+' '+any+' '+all;").unwrap();
        assert_eq!(d.text_content(1),"14 true true");
        vm.run(&mut d,"let count=0;values.forEach(x=>{count+=x;});let skip=true||values.map(x=>missing(x));").unwrap();
        assert_eq!(vm.vars.get("count"),Some(&Val::Num(10.)));assert!(vm.environments.iter().all(Option::is_none));
    }
    #[test] fn closures_and_transaction_rollback(){
        let mut d=Dom::parse("<p id='out'>old</p>");let mut vm=Runtime::default();
        vm.run(&mut d,"function make(n){return ()=>{n+=1;return n;};}let a=make(10),b=make(20);let first=a();let second=b();").unwrap();
        assert_eq!(vm.vars.get("first"),Some(&Val::Num(11.)));assert_eq!(vm.vars.get("second"),Some(&Val::Num(21.)));
        assert!(vm.run(&mut d,"a();missing();").is_err());
        vm.run(&mut d,"let next=a();let add=x=>y=>x+y;let plus=add(5);let answer=plus(7);").unwrap();
        assert_eq!(vm.vars.get("next"),Some(&Val::Num(12.)));assert_eq!(vm.vars.get("answer"),Some(&Val::Num(12.)));
    }
    #[test] fn arrow_promise_and_named_callbacks(){
        let mut d=Dom::parse("<p id='out'>old</p>");let mut vm=Runtime::default();
        vm.run(&mut d,"let out=0;let double=x=>x*2;Promise.resolve(6).then(double).then(x=>{out=x;});").unwrap();
        assert_eq!(vm.vars.get("out"),Some(&Val::Num(12.)));
        assert!(vm.run(&mut d,"let bad=(x,)=>x;").is_err());
    }
    #[test] fn shared_objects_and_arrays(){
        let mut d=Dom::parse("<p id='out'>old</p>");let mut vm=Runtime::default();
        vm.run(&mut d,"let a={items:[1,2]};let b=a;let c=a.items;b.items.push(3);c[0]+=9;b.name='ok';let same=a===b;let sameArray=c===a.items;let out=JSON.stringify(a);").unwrap();
        assert_eq!(vm.vars.get("same"),Some(&Val::Bool(true)));assert_eq!(vm.vars.get("sameArray"),Some(&Val::Bool(true)));
        assert_eq!(vm.vars.get("out"),Some(&Val::Text("{\"items\":[10,2,3],\"name\":\"ok\"}".into())));
        vm.run(&mut d,"let tail=c.pop();c.unshift(4);let start=c.shift();c.reverse();c.length=1;let state=JSON.stringify(c);").unwrap();
        assert_eq!(vm.vars.get("tail"),Some(&Val::Num(3.)));assert_eq!(vm.vars.get("start"),Some(&Val::Num(4.)));assert_eq!(vm.vars.get("state"),Some(&Val::Text("[2]".into())));
    }
    #[test] fn heap_rollback_and_cycles(){
        let mut d=Dom::parse("<p id='out'>old</p>");let mut vm=Runtime::default();
        vm.run(&mut d,"let obj={n:1};let alias=obj;let list=[obj];").unwrap();
        assert!(vm.run(&mut d,"alias.n=7;list.push(9);document.getElementById('out').textContent='bad';missing();").is_err());
        assert_eq!(d.text_content(1),"old");
        vm.run(&mut d,"let state=JSON.stringify(list);obj.self=obj;let same=obj.self===obj;").unwrap();
        assert_eq!(vm.vars.get("state"),Some(&Val::Text("[{\"n\":1}]".into())));assert_eq!(vm.vars.get("same"),Some(&Val::Bool(true)));
        assert!(vm.run(&mut d,"let invalid=JSON.stringify(obj);").is_err());
        assert!(vm.run(&mut d,"list[99]=0;").is_err());
        assert!(vm.run(&mut d,"for(let i=0;i<513;i++){let x={};}").is_err());
    }
    #[test] fn shared_array_callback_and_async(){
        let mut d=Dom::parse("<p id='out'>old</p>");let mut vm=Runtime::default();
        vm.run(&mut d,"let list=[1,2,3];list.forEach((v,i,a)=>{if(i===0){a[1]=9;}});let out=list.join(',');let obj={n:2};Promise.resolve(obj).then(v=>{v.n=8;});").unwrap();
        assert_eq!(vm.vars.get("out"),Some(&Val::Text("1,9,3".into())));
        vm.run(&mut d,"let result=obj.n;").unwrap();assert_eq!(vm.vars.get("result"),Some(&Val::Num(8.)));
    }
    #[test] fn promise_all_order_and_empty(){
        let mut d=Dom::parse("<p>test</p>");let mut vm=Runtime::default();
        vm.run(&mut d,"let out='';let first=Promise.resolve(2).then(x=>x*3);Promise.all([first,4,Promise.resolve(9)]).then(v=>{out=JSON.stringify(v);});let empty='';Promise.all([]).then(v=>{empty=JSON.stringify(v);});").unwrap();
        assert_eq!(vm.vars.get("out"),Some(&Val::Text("[6,4,9]".into())));
        assert_eq!(vm.vars.get("empty"),Some(&Val::Text("[]".into())));
        vm.run(&mut d,"let pending=Promise.race([]);let never=0;pending.then(v=>{never=1;});").unwrap();
        assert_eq!(vm.vars.get("never"),Some(&Val::Num(0.)));
    }
    #[test] fn promise_race_and_rejection(){
        let mut d=Dom::parse("<p>test</p>");let mut vm=Runtime::default();
        vm.run(&mut d,"let winner='';let slow=Promise.resolve('slow').then(x=>x);Promise.race([slow,'fast']).then(x=>{winner=x;});let error='';Promise.all([1,Promise.reject('bad'),3]).catch(x=>{error=x;});").unwrap();
        assert_eq!(vm.vars.get("winner"),Some(&Val::Text("fast".into())));
        assert_eq!(vm.vars.get("error"),Some(&Val::Text("bad".into())));
        vm.run(&mut d,"let rejected='';Promise.race([Promise.reject('no'),4]).catch(x=>{rejected=x;});").unwrap();
        assert_eq!(vm.vars.get("rejected"),Some(&Val::Text("no".into())));
    }
    #[test] fn promise_settled_and_finally(){
        let mut d=Dom::parse("<p>test</p>");let mut vm=Runtime::default();
        vm.run(&mut d,"let summary='';Promise.allSettled([2,Promise.reject('bad')]).then(v=>{summary=JSON.stringify(v);});let order='';Promise.resolve(4).finally(()=>{order=order+'F';return Promise.resolve(9);}).then(v=>{order=order+v;});Promise.reject('old').finally(()=>Promise.reject('new')).catch(v=>{order=order+v;});").unwrap();
        assert_eq!(vm.vars.get("summary"),Some(&Val::Text("[{\"status\":\"fulfilled\",\"value\":2},{\"reason\":\"bad\",\"status\":\"rejected\"}]".into())));
        assert_eq!(vm.vars.get("order"),Some(&Val::Text("F4new".into())));
        vm.run(&mut d,"let pass='';Promise.reject('original').finally(()=>2).catch(v=>{pass=v;});").unwrap();
        assert_eq!(vm.vars.get("pass"),Some(&Val::Text("original".into())));
    }
    #[test] fn promise_aggregate_limits_and_rollback(){
        let mut d=Dom::parse("<p>test</p>");let mut vm=Runtime::default();
        assert!(vm.run(&mut d,"let a=[];for(let i=0;i<17;i++){a.push(i);}Promise.all(a);").is_err());
        assert!(vm.promises.is_empty());assert!(vm.arrays.is_empty());
        assert!(vm.run(&mut d,"Promise.all([1,2]).then(()=>missing());").is_err());
        assert!(vm.promises.is_empty());assert!(vm.microtasks.is_empty());
    }
    #[test] fn fetch_transaction_and_response(){
        let mut d=Dom::parse("<p id='out'>old</p>");let mut vm=Runtime::default();vm.enable_fetch();
        assert!(vm.run(&mut d,"fetch('/discard');missing();").is_err());
        assert!(vm.take_fetch_requests().is_empty());assert!(!vm.has_fetch_work());
        vm.run(&mut d,"let seen=0;let url='';fetch('/data').then(r=>{seen=r.status;url=r.url;return r.json();}).then(v=>{document.getElementById('out').textContent=v.name;});").unwrap();
        let req=vm.take_fetch_requests();assert_eq!(req.len(),1);assert_eq!(req[0].target,"/data");assert_eq!(d.text_content(1),"old");
        assert!(vm.complete_fetch(&mut d,req[0].id,Ok(FetchResponse{status:200,url:"https://example.com/data".into(),body:"{\"name\":\"ready\"}".into(),..Default::default()})));
        assert_eq!(d.text_content(1),"ready");assert_eq!(vm.vars.get("seen"),Some(&Val::Num(200.)));assert!(!vm.has_fetch_work());
        assert!(!vm.complete_fetch(&mut d,req[0].id,Err("duplicate".into())));
    }
    #[test] fn fetch_errors_body_and_status(){
        let mut d=Dom::parse("<p>test</p>");let mut vm=Runtime::default();vm.enable_fetch();
        vm.run(&mut d,"let message='';let ok=true;fetch('/missing').then(r=>{ok=r.ok;return r.text();}).then(t=>{message=t;});let failure='';fetch('/bad').catch(e=>{failure=e;});").unwrap();
        let req=vm.take_fetch_requests();
        vm.complete_fetch(&mut d,req[0].id,Ok(FetchResponse{status:404,url:"https://example.com/missing".into(),body:"not found".into(),..Default::default()}));
        vm.complete_fetch(&mut d,req[1].id,Err("network error".into()));
        assert_eq!(vm.vars.get("message"),Some(&Val::Text("not found".into())));assert_eq!(vm.vars.get("ok"),Some(&Val::Bool(false)));assert_eq!(vm.vars.get("failure"),Some(&Val::Text("network error".into())));
        vm.run(&mut d,"let used=false;let rejected='';fetch('/json').then(r=>{r.text();used=r.bodyUsed;return r.json();}).catch(e=>{rejected=e;});").unwrap();
        let id=vm.take_fetch_requests()[0].id;vm.complete_fetch(&mut d,id,Ok(FetchResponse{status:200,url:"https://example.com/json".into(),body:"{}".into(),..Default::default()}));
        assert_eq!(vm.vars.get("used"),Some(&Val::Bool(true)));assert_eq!(vm.vars.get("rejected"),Some(&Val::Text("Response body already used".into())));
    }
    #[test] fn fetch_callback_rollback(){
        let mut d=Dom::parse("<p id='out'>old</p>");let mut vm=Runtime::default();vm.enable_fetch();
        vm.run(&mut d,"fetch('/data').then(r=>{document.getElementById('out').textContent='bad';fetch('/another');missing();});").unwrap();
        let id=vm.take_fetch_requests()[0].id;vm.complete_fetch(&mut d,id,Ok(FetchResponse{status:200,url:"https://example.com/data".into(),body:"ok".into(),..Default::default()}));
        assert_eq!(d.text_content(1),"old");assert!(vm.take_fetch_requests().is_empty());assert!(!vm.has_fetch_work());assert!(vm.last_error.is_some());
    }
    #[test] fn fetch_bad_json_and_limit(){
        let mut d=Dom::parse("<p>test</p>");let mut vm=Runtime::default();vm.enable_fetch();
        vm.run(&mut d,"let failure='';fetch('/bad').then(r=>r.json()).catch(e=>{failure=e;});").unwrap();
        let id=vm.take_fetch_requests()[0].id;vm.complete_fetch(&mut d,id,Ok(FetchResponse{status:200,url:"https://example.com/bad".into(),body:"[{\"a\":1},]".into(),..Default::default()}));
        assert!(matches!(vm.vars.get("failure"),Some(Val::Text(s)) if !s.is_empty()));assert!(vm.arrays.is_empty());assert!(vm.objects.is_empty());
        assert!(vm.run(&mut d,"fetch('/1');fetch('/2');fetch('/3');fetch('/4');").is_err());assert!(vm.take_fetch_requests().is_empty());
    }
    #[test] fn dom_text_and_reference_identity(){
        let mut d=Dom::parse("<p id='out'>old</p>");let mut vm=Runtime::default();
        vm.run(&mut d,"let p=document.getElementById('out');let old=p.firstChild;p.textContent='new';let detached=old.isConnected;let oldText=old.nodeValue;let t=document.createTextNode('!');let returned=p.appendChild(t);t.nodeValue='?';let kind=t.nodeType;let same=returned===t;").unwrap();
        assert_eq!(d.text_content(1),"new?");
        assert_eq!(vm.vars.get("oldText"),Some(&Val::Text("old".into())));
        assert_eq!(vm.vars.get("detached"),Some(&Val::Bool(false)));
        assert_eq!(vm.vars.get("kind"),Some(&Val::Num(3.)));assert_eq!(vm.vars.get("same"),Some(&Val::Bool(true)));
        vm.run(&mut d,"p.textContent='';let empty=p.childNodes.length;").unwrap();
        assert_eq!(vm.vars.get("empty"),Some(&Val::Num(0.)));
    }
    #[test] fn dom_insert_and_scoped_queries(){
        let mut d=Dom::parse("<section id='a'><p class='x y' id='one'>1</p> <p class='x' id='two'>2</p></section><p class='x' id='outside'>3</p>");let mut vm=Runtime::default();
        vm.run(&mut d,"let a=document.getElementById('a');let one=a.querySelector('#one');let two=a.querySelector('#two');let next=one.nextElementSibling;let text=one.nextSibling;let owner=two.closest('section');let list=a.getElementsByClassName('x y');let all=document.getElementsByTagName('P');let swapped=a.insertBefore(two,one);let first=a.firstElementChild;let same=first===two&&swapped===two&&owner===a&&next===two;let count=list.length;let total=all.length;let textType=text.nodeType;").unwrap();
        assert_eq!(vm.vars.get("same"),Some(&Val::Bool(true)));assert_eq!(vm.vars.get("count"),Some(&Val::Num(1.)));assert_eq!(vm.vars.get("total"),Some(&Val::Num(3.)));assert_eq!(vm.vars.get("textType"),Some(&Val::Num(3.)));
        assert_eq!(d.text_content(1),"21 ");
        assert!(vm.run(&mut d,"a.insertBefore(one,document.getElementById('outside'));").is_err());
        assert!(vm.run(&mut d,"two.insertBefore(a,null);").is_err());
        assert_eq!(d.text_content(1),"21 ");
        vm.run(&mut d,"let gone=a.removeChild(two);let disconnected=gone.isConnected;let missing=a.querySelector('#outside');one.setAttribute('data-test','yes');let value=one.getAttribute('data-test');").unwrap();
        assert_eq!(vm.vars.get("disconnected"),Some(&Val::Bool(false)));assert_eq!(vm.vars.get("missing"),Some(&Val::Null));assert_eq!(vm.vars.get("value"),Some(&Val::Text("yes".into())));
    }
    #[test] fn gc_reclaims_cycles_and_temporary_collections(){
        let mut d=Dom::parse("<p>test</p>");let mut vm=Runtime::default();
        vm.run(&mut d,"let keep={n:7};let alias=keep;let trash={};trash.self=trash;trash=null;").unwrap();
        assert_eq!(vm.objects.len(),1);
        for _ in 0..600{
            vm.run(&mut d,"let tmp=[{a:1}, {b:2}];tmp=null;Promise.resolve(3).then(x=>x+1);").unwrap();
        }
        assert_eq!(vm.objects.len(),1);assert!(vm.arrays.is_empty());assert!(vm.promises.is_empty());
        assert!(vm.functions.is_empty());
        vm.run(&mut d,"let same=alias===keep;let n=alias.n;").unwrap();
        assert_eq!(vm.vars.get("same"),Some(&Val::Bool(true)));assert_eq!(vm.vars.get("n"),Some(&Val::Num(7.)));
    }
    #[test] fn gc_preserves_closures_events_and_timers(){
        let mut d=Dom::parse("<button id='b'>click</button><p id='out'>old</p>");let mut vm=Runtime::default();
        vm.run(&mut d,"function make(){let obj={n:2};return ()=>{obj.n++;return obj.n;};}let inc=make();let btn=document.getElementById('b');btn.addEventListener('click',()=>{document.getElementById('out').textContent=inc();});setTimeout(()=>{document.getElementById('out').textContent=inc();},50);").unwrap();
        for _ in 0..70{vm.run(&mut d,"let tmp=make();tmp=null;").unwrap();}
        assert_eq!(vm.objects.len(),1);
        let button=d.document_order().into_iter().find(|&i|d.nodes[i].attr("id")==Some("b")).unwrap();
        let code=d.nodes[button].attr("onclick").unwrap().to_owned();vm.run(&mut d,&code).unwrap();
        let out=d.document_order().into_iter().find(|&i|d.nodes[i].attr("id")==Some("out")).unwrap();
        assert_eq!(d.text_content(out),"3");vm.timers[0].0=Instant::now();assert!(vm.poll_timer(&mut d));assert_eq!(d.text_content(out),"4");
        vm.run(&mut d,"inc=null;").unwrap();assert!(vm.objects.is_empty());
    }
    #[test] fn gc_keeps_pending_fetch_and_ready_callbacks(){
        let mut d=Dom::parse("<p id='out'>old</p>");let mut vm=Runtime::default();vm.enable_fetch();vm.begin_loading();
        vm.run(&mut d,"let state={n:0};document.addEventListener('DOMContentLoaded',()=>{state.n+=1;});document.addEventListener('DOMContentLoaded',()=>{state.n+=2;});fetch('/data').then(r=>r.json()).then(v=>{state.n+=v.n;});").unwrap();
        let req=vm.take_fetch_requests();assert_eq!(req.len(),1);
        vm.finish_loading(&mut d);vm.run(&mut d,"let before=state.n;").unwrap();assert_eq!(vm.vars.get("before"),Some(&Val::Num(3.)));
        vm.complete_fetch(&mut d,req[0].id,Ok(FetchResponse{status:200,url:"https://example.com/data".into(),body:"{\"n\":4}".into(),..Default::default()}));
        vm.run(&mut d,"let after=state.n;").unwrap();assert_eq!(vm.vars.get("after"),Some(&Val::Num(7.)));assert!(vm.promises.is_empty());
        vm.run(&mut d,"fetch('/next');").unwrap();let next=vm.take_fetch_requests();
        assert_ne!(req[0].id,next[0].id);assert!(!vm.complete_fetch(&mut d,req[0].id,Err("stale".into())));
    }
    #[test] fn gc_preserves_reachable_settled_promise_and_rollback(){
        let mut d=Dom::parse("<p>test</p>");let mut vm=Runtime::default();
        vm.run(&mut d,"let p=Promise.resolve({n:5});let held={p:p};p=null;").unwrap();
        assert_eq!(vm.promises.len(),1);
        assert!(vm.run(&mut d,"held=null;missing();").is_err());
        vm.run(&mut d,"let out=0;let saved=held.p;saved.then(v=>{out=v.n;});").unwrap();
        assert_eq!(vm.vars.get("out"),Some(&Val::Num(5.)));
        vm.run(&mut d,"held=null;saved=null;").unwrap();assert!(vm.objects.is_empty());assert!(vm.promises.is_empty());
    }
    #[test] fn explicit_throw_and_finally(){
        let mut d=Dom::parse("<p>test</p>");let mut vm=Runtime::default();
        vm.run(&mut d,"let out='';let e='outer';try{out='A';throw new Error('bad');out='never';}catch(e){out=out+e.message;}finally{out=out+'F';}let original=e;").unwrap();
        assert_eq!(vm.vars.get("out"),Some(&Val::Text("AbadF".into())));
        assert_eq!(vm.vars.get("original"),Some(&Val::Text("outer".into())));
        vm.run(&mut d,"try{try{throw null;}finally{out=out+'X';}}catch(v){out=out+v;}").unwrap();
        assert_eq!(vm.vars.get("out"),Some(&Val::Text("AbadFXnull".into())));
        vm.run(&mut d,"try{throw 2;}catch{out=out+'Y';}").unwrap();
        assert_eq!(vm.vars.get("out"),Some(&Val::Text("AbadFXnullY".into())));
    }
    #[test] fn exceptions_cross_function_boundaries(){
        let mut d=Dom::parse("<p>test</p>");let mut vm=Runtime::default();
        vm.run(&mut d,"function fail(){throw {n:7};}let out=0;try{fail();}catch(err){out=err.n;}function f(){try{return 1;}finally{return 2;}}let answer=f();function g(){try{throw 'old';}finally{return 3;}}let rescued=g();").unwrap();
        assert_eq!(vm.vars.get("out"),Some(&Val::Num(7.)));assert_eq!(vm.vars.get("answer"),Some(&Val::Num(2.)));assert_eq!(vm.vars.get("rescued"),Some(&Val::Num(3.)));
        vm.run(&mut d,"function make(x){try{throw 4;}catch(e){return ()=>x+e;}}let fnc=make(8);").unwrap();
        vm.run(&mut d,"let closureResult=fnc();").unwrap();assert_eq!(vm.vars.get("closureResult"),Some(&Val::Num(12.)));
    }
    #[test] fn finally_loop_completion(){
        let mut d=Dom::parse("<p>test</p>");let mut vm=Runtime::default();
        vm.run(&mut d,"let n=0;for(let i=0;i<4;i++){try{if(i===1){continue;}if(i===2){break;}n+=10;}finally{n+=1;}}").unwrap();
        assert_eq!(vm.vars.get("n"),Some(&Val::Num(13.)));
        vm.run(&mut d,"let value='';try{try{throw 'old';}finally{throw 'new';}}catch(e){value=e;}").unwrap();
        assert_eq!(vm.vars.get("value"),Some(&Val::Text("new".into())));
    }
    #[test] fn promise_callback_throw_rejects(){
        let mut d=Dom::parse("<p>test</p>");let mut vm=Runtime::default();
        vm.run(&mut d,"let out='';Promise.resolve(1).then(v=>{throw new TypeError('bad');}).catch(e=>{out=e.name+':'+e.message;return 2;}).then(v=>{out=out+v;});Promise.resolve(3).finally(()=>{throw 'F';}).catch(e=>{out=out+e;});").unwrap();
        // Separate chains share the FIFO queue: the finally rejection runs before the last then.
        assert_eq!(vm.vars.get("out"),Some(&Val::Text("TypeError:badF2".into())));
    }
    #[test] fn uncatchable_engine_errors_and_rollback(){
        let mut d=Dom::parse("<p id='out'>old</p>");let mut vm=Runtime::default();
        vm.run(&mut d,"let n=1;").unwrap();
        for code in ["try{n=2;while(true){n++;}}catch(e){n=99;}","try{n=2;missing();}catch(e){n=99;}","try{n=2;}","try{n=2;throw 3;}finally{n=4;}","try{throw 1;}catch(e){return 2;}"]{
            assert!(vm.run(&mut d,code).is_err(),"{code}");assert_eq!(vm.vars.get("n"),Some(&Val::Num(1.)));assert!(vm.thrown.is_none());
        }
        assert!(vm.run(&mut d,"document.getElementById('out').textContent='changed';throw 0;").is_err());assert_eq!(d.text_content(1),"old");
    }
    #[test] fn prototype_lookup_own_keys_and_cycles(){
        let mut d=Dom::parse("<p>test</p>");let mut vm=Runtime::default();
        vm.run(&mut d,"let p={n:2};let o=Object.create(p);let inherited=o.n;let own=Object.hasOwn(o,'n');o.n=4;let keys=Object.keys(o).join(',');let parent=Object.getPrototypeOf(o)===p;let direct=o.hasOwnProperty('n');").unwrap();
        assert_eq!(vm.vars.get("inherited"),Some(&Val::Num(2.)));assert_eq!(vm.vars.get("own"),Some(&Val::Bool(false)));assert_eq!(vm.vars.get("keys"),Some(&Val::Text("n".into())));assert_eq!(vm.vars.get("parent"),Some(&Val::Bool(true)));assert_eq!(vm.vars.get("direct"),Some(&Val::Bool(true)));
        assert!(vm.run(&mut d,"p.n=9;Object.setPrototypeOf(p,o);").is_err());
        vm.run(&mut d,"let saved=p.n;Object.setPrototypeOf(o,null);let detached=Object.getPrototypeOf(o)===null;").unwrap();
        assert_eq!(vm.vars.get("saved"),Some(&Val::Num(2.)));assert_eq!(vm.vars.get("detached"),Some(&Val::Bool(true)));
    }
    #[test] fn class_methods_and_inheritance(){
        let mut d=Dom::parse("<p>test</p>");let mut vm=Runtime::default();
        vm.run(&mut d,"class Counter{constructor(n){this.n=n;}add(x){this.n+=x;return this.n;}read(){return this.n;}}class Child extends Counter{double(){return this.read()*2;}}let c=new Child(5);let a=c.add(2);let b=c.double();let kind=c instanceof Counter&&c instanceof Child;let keys=Object.keys(c).join(',');let protoKeys=Object.keys(Counter.prototype).length;let serialized=JSON.stringify(c);").unwrap();
        assert_eq!(vm.vars.get("a"),Some(&Val::Num(7.)));assert_eq!(vm.vars.get("b"),Some(&Val::Num(14.)));assert_eq!(vm.vars.get("kind"),Some(&Val::Bool(true)));assert_eq!(vm.vars.get("keys"),Some(&Val::Text("n".into())));assert_eq!(vm.vars.get("protoKeys"),Some(&Val::Num(0.)));assert_eq!(vm.vars.get("serialized"),Some(&Val::Text("{\"n\":7}".into())));
        vm.run(&mut d,"let again=c.add(3);").unwrap();assert_eq!(vm.vars.get("again"),Some(&Val::Num(10.)));
        assert!(vm.run(&mut d,"Counter(1);").is_err());
        assert!(vm.run(&mut d,"class Unsupported extends Counter{constructor(){super(1);}}").is_err());
    }
    #[test] fn lexical_this_and_prototype_gc(){
        let mut d=Dom::parse("<p>test</p>");let mut vm=Runtime::default();
        vm.run(&mut d,"class Box{constructor(n){this.n=n;}reader(){return ()=>this.n;}}let box=new Box(8);let read=box.reader();box=null;Box=null;").unwrap();
        vm.run(&mut d,"let result=read();").unwrap();assert_eq!(vm.vars.get("result"),Some(&Val::Num(8.)));assert!(!vm.prototypes.is_empty());
        vm.run(&mut d,"read=null;").unwrap();assert!(vm.objects.is_empty());assert!(vm.functions.is_empty());assert!(vm.prototypes.is_empty());assert!(vm.nonenumerable.is_empty());
    }
    #[test] fn async_await_order_and_multiple_resumptions(){
        let mut d=Dom::parse("<p>test</p>");let mut vm=Runtime::default();
        vm.run(&mut d,"let order='';async function work(n){order=order+'A';let v=await Promise.resolve(n+1);order=order+'B';v=await v*2;order=order+'C';return v;}let p=work(3);order=order+'0';queueMicrotask(()=>{order=order+'M';});p.then(v=>{order=order+v;});").unwrap();
        assert_eq!(vm.vars.get("order"),Some(&Val::Text("A0BMC8".into())));
        assert!(vm.environments.iter().all(Option::is_none));
    }
    #[test] fn async_fetch_suspends_across_transactions(){
        let mut d=Dom::parse("<p id='out'>old</p>");let mut vm=Runtime::default();vm.enable_fetch();
        vm.run(&mut d,"let calls=0;async function load(){let local={n:2};calls++;let r=await fetch('/data');let v=await r.json();document.getElementById('out').textContent=local.n+v.n;return v.n;}let pending=load();").unwrap();
        assert_eq!(vm.vars.get("calls"),Some(&Val::Num(1.)));assert_eq!(d.text_content(1),"old");
        let req=vm.take_fetch_requests();assert_eq!(req.len(),1);
        vm.run(&mut d,"let trash={};trash=null;let result=0;pending.then(v=>{result=v;});").unwrap();
        assert!(vm.complete_fetch(&mut d,req[0].id,Ok(FetchResponse{status:200,url:"https://example.com/data".into(),body:"{\"n\":5}".into(),..Default::default()})));
        assert_eq!(d.text_content(1),"7");assert_eq!(vm.vars.get("calls"),Some(&Val::Num(1.)));assert_eq!(vm.vars.get("result"),Some(&Val::Num(5.)));
        assert!(vm.environments.iter().all(Option::is_none));
    }
    #[test] fn async_throw_rejection_and_return_await(){
        let mut d=Dom::parse("<p>test</p>");let mut vm=Runtime::default();
        vm.run(&mut d,"let out='';async function fail(){await Promise.reject('bad');out='never';}fail().catch(e=>{out=out+e;});let f=async function(x){return await Promise.resolve(x+1);};f(5).then(v=>{out=out+v;});async function thrown(){throw 'X';}thrown().catch(e=>{out=out+e;});").unwrap();
        assert_eq!(vm.vars.get("out"),Some(&Val::Text("Xbad6".into())));
        vm.run(&mut d,"async function plain(){return 4;}let p=plain();let result=0;p.then(v=>{result=v;});").unwrap();
        assert_eq!(vm.vars.get("result"),Some(&Val::Num(4.)));
    }
    #[test] fn async_fatal_errors_rollback(){
        let mut d=Dom::parse("<p id='out'>old</p>");let mut vm=Runtime::default();vm.enable_fetch();
        for code in ["await Promise.resolve(1);","async function bad(){await 1;while(true){}}bad();","async function bad(){let a=1+await Promise.resolve(1);}bad();","async function bad(){try{await 1;}catch(e){}}bad();","async function bad(){await 1;fetch('/x');missing();}bad();"]{
            assert!(vm.run(&mut d,code).is_err(),"{code}");
            assert!(vm.take_fetch_requests().is_empty());assert!(vm.promises.is_empty());assert!(vm.environments.is_empty());assert!(vm.functions.is_empty());
        }
    }
    #[test] fn fetch_options_and_safe_response_headers(){
        let mut d=Dom::parse("<p>test</p>");let mut vm=Runtime::default();vm.enable_fetch();
        vm.run(&mut d,"let status=0;let mime='';let redirected=false;let secret=true;let length='';fetch('/data',{method:'head',redirect:'follow',credentials:'omit',headers:{Accept:'application/json','Accept-Language':'ru'}}).then(r=>{status=r.status;mime=r.headers.get('Content-Type');secret=r.headers.has('Set-Cookie');redirected=r.redirected;let h=r.headers;length=h.get('Content-Length');});").unwrap();
        let requests=vm.take_fetch_requests();assert_eq!(requests.len(),1);let req=&requests[0];
        assert_eq!(req.method,FetchMethod::Head);assert!(req.follow_redirects);assert_eq!(req.headers.get("accept").map(String::as_str),Some("application/json"));
        let headers=HashMap::from([("content-type".into(),"application/json".into()),("content-length".into(),"42".into()),("set-cookie".into(),"private".into())]);
        assert!(vm.complete_fetch(&mut d,req.id,Ok(FetchResponse{status:200,url:"https://example.com/final".into(),headers,redirected:true,..Default::default()})));
        assert_eq!(vm.vars.get("status"),Some(&Val::Num(200.)));assert_eq!(vm.vars.get("mime"),Some(&Val::Text("application/json".into())));assert_eq!(vm.vars.get("secret"),Some(&Val::Bool(false)));assert_eq!(vm.vars.get("redirected"),Some(&Val::Bool(true)));assert_eq!(vm.vars.get("length"),Some(&Val::Text("42".into())));
        vm.run(&mut d,"fetch('/plain');").unwrap();let req=vm.take_fetch_requests().pop().unwrap();assert_eq!(req.method,FetchMethod::Get);assert!(!req.follow_redirects);assert!(req.headers.is_empty());
    }
    #[test] fn fetch_options_fail_closed(){
        let mut d=Dom::parse("<p>test</p>");let mut vm=Runtime::default();vm.enable_fetch();
        for source in [
            "fetch('/x',{method:'POST'});","fetch('/x',{credentials:'include'});","fetch('/x',{redirect:'manual'});",
            "fetch('/x',{headers:{Cookie:'secret'}});","fetch('/x',{headers:{Authorization:'secret'}});",
            "fetch('/x',{headers:{Accept:'a',accept:'b'}});","fetch('/x',{headers:{Accept:'a\\r\\nb'}});",
            "fetch('/x',{body:'secret'});","fetch('/x',{mode:'cors'});","fetch('/x',{headers:{Accept:1}});"
        ]{
            assert!(vm.run(&mut d,source).is_err(),"{source}");
            assert!(vm.take_fetch_requests().is_empty());assert!(!vm.has_fetch_work());assert_eq!(vm.fetch_count,0);
        }
    }
    #[test] fn storage_transactions_and_isolation(){
        let mut d=Dom::parse("<p>test</p>");let local=storage::SharedBank::default();let session=storage::SharedBank::default();
        let ctx=storage::Context{origin:"https://a.test".into(),local:local.clone(),session:session.clone()};
        let mut vm=Runtime::default();vm.enable_storage(ctx.clone());
        vm.run(&mut d,"localStorage.setItem('name','first');sessionStorage.setItem('count',7);let a=localStorage.key(0);let b=sessionStorage.getItem('count');").unwrap();
        assert_eq!(vm.vars.get("a"),Some(&Val::Text("name".into())));assert_eq!(vm.vars.get("b"),Some(&Val::Text("7".into())));
        assert!(vm.run(&mut d,"localStorage.setItem('name','bad');sessionStorage.clear();missing();").is_err());
        let mut other=Runtime::default();other.enable_storage(storage::Context{session:Default::default(),..ctx.clone()});
        other.run(&mut d,"let a=localStorage.getItem('name');let b=sessionStorage.getItem('count');localStorage.setItem('other','yes');").unwrap();
        assert_eq!(other.vars.get("a"),Some(&Val::Text("first".into())));assert_eq!(other.vars.get("b"),Some(&Val::Null));
        vm.run(&mut d,"let fresh=localStorage.getItem('other');let n=localStorage.length;let retained=sessionStorage.getItem('count');").unwrap();
        assert_eq!(vm.vars.get("fresh"),Some(&Val::Text("yes".into())));assert_eq!(vm.vars.get("n"),Some(&Val::Num(2.)));assert_eq!(vm.vars.get("retained"),Some(&Val::Text("7".into())));
        other.enable_storage(storage::Context{origin:"https://b.test".into(),..ctx});
        other.run(&mut d,"let n=localStorage.length;let m=sessionStorage.length;").unwrap();assert_eq!(other.vars.get("n"),Some(&Val::Num(0.)));assert_eq!(other.vars.get("m"),Some(&Val::Num(0.)));
    }
    #[test] fn storage_async_commit_and_revocation(){
        let mut d=Dom::parse("<p>test</p>");let mut vm=Runtime::default();vm.enable_fetch();
        let local=storage::SharedBank::default();vm.enable_storage(storage::Context{origin:"https://a.test".into(),local:local.clone(),session:Default::default()});
        vm.run(&mut d,"let handle=localStorage;fetch('/data').then(r=>r.text()).then(v=>{handle.setItem('data',v);});").unwrap();
        let id=vm.take_fetch_requests()[0].id;
        vm.complete_fetch(&mut d,id,Ok(FetchResponse{status:200,url:"https://a.test/data".into(),body:"ok".into(),..Default::default()}));
        assert_eq!(local.lock().unwrap().get("https://a.test").get("data"),Some("ok"));
        vm.disable_storage();assert!(vm.run(&mut d,"handle.setItem('data','bad');").is_err());
        assert_eq!(local.lock().unwrap().get("https://a.test").get("data"),Some("ok"));
    }
    #[test] fn performance_readonly_transactions_share_dom_and_code(){
        let mut d=Dom::parse(&format!("<div>{}</div>","<p>row</p>".repeat(2000)));
        let mut vm=Runtime::default();
        vm.run(&mut d,"function work(n){let a=0;for(let i=0;i<10;i++){a+=i;}return a+n;}let result=0;").unwrap();
        let snapshot=d.clone();let revision=d.revision();
        let code=vm.functions.get("work").unwrap().body.clone();
        for _ in 0..100{
            vm.run(&mut d,"result=work(1);").unwrap();
            assert!(d.shares_nodes(&snapshot));assert_eq!(d.revision(),revision);
            assert!(Arc::ptr_eq(&code,&vm.functions.get("work").unwrap().body));
        }
        assert_eq!(vm.vars.get("result"),Some(&Val::Num(46.)));
        assert!(vm.run(&mut d,"document.querySelector('p').textContent='bad';missing();").is_err());
        assert!(d.shares_nodes(&snapshot));assert_eq!(d.revision(),revision);
        vm.run(&mut d,"document.querySelector('p').textContent='good';").unwrap();
        assert!(!d.shares_nodes(&snapshot));assert_eq!(snapshot.text_content(2),"row");assert_eq!(d.text_content(2),"good");
    }
    #[test] fn numeric_literals_escapes_bitwise_and_iife(){
        let mut d=Dom::parse("<p id='out'>old</p>");let mut vm=Runtime::default();
        vm.run(&mut d,r#"let x=0;!function(){x=(0xff&0b1010)|0o4;}();let s="\u041f\u0440\u0438\u0432\u0435\u0442 \x21 \u{1F600} \uD83D\uDE00";let n=1.2e3+.5;let a=(-1>>>0);let b=~0;let c=1+2<<3;let k=7;k^=3;k<<=2;let t=false&&(~3+1e2);let v=void 0;document.getElementById('out').textContent=s;"#).unwrap();
        for (key,expected) in [("x",14.),("n",1200.5),("a",4294967295.),("b",-1.),("c",24.),("k",16.)]{assert_eq!(vm.vars.get(key),Some(&Val::Num(expected)),"{key}");}
        assert_eq!(vm.vars.get("v"),Some(&Val::Undefined));assert_eq!(vm.vars.get("t"),Some(&Val::Bool(false)));
        assert_eq!(d.text_content(1),"Привет ! 😀 😀");
        let original=d.clone();
        for bad in ["let y=0x;","let y=0b102;","let y=1e+;","let y='\\uD800';","let y='\\u{110000}';"]{
            assert!(vm.run(&mut d,bad).is_err(),"{bad}");assert!(d.shares_nodes(&original));
        }
    }
    #[test] fn script_failure_history_survives_later_success(){
        let mut d=Dom::parse("<p>test</p>");let mut vm=Runtime::default();
        vm.execute(&mut d,"let a=@;");vm.execute(&mut d,"let b=1;");
        assert_eq!(vm.skipped,1);assert_eq!(vm.executed,1);assert!(vm.last_error.is_none());
        assert_eq!(vm.script_errors.len(),1);assert!(vm.script_errors[0].contains("U+0040"));
    }
    #[test] fn event_state(){let mut d=Dom::parse("<p id='x'>0</p>");let mut vm=Runtime::default();vm.run(&mut d,"let n=0;").unwrap();for _ in 0..2{vm.run(&mut d,"n=n+1;document.querySelector('#x').textContent=n;").unwrap();}assert_eq!(super::super::layout(&d,&[])[0].text,"2");}
}
