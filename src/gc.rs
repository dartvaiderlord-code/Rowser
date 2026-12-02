//! Mark-and-sweep at interpreter transaction boundaries, never during evaluation.
use super::{Dom,Runtime,Val,Reaction,Microtask,Token};
use std::collections::HashSet;

#[derive(Clone,Debug,Eq,Hash,PartialEq)]
enum Mark{Array(usize),Object(usize),Promise(usize),Function(String),Environment(usize)}
fn value(v:&Val,work:&mut Vec<Mark>){
    let m=match v{
        Val::Array(id)=>Mark::Array(*id),
        Val::Object(id)=>Mark::Object(*id),
        Val::Promise(id)=>Mark::Promise(*id),
        Val::Function(name)=>Mark::Function(name.clone()),
        _=>return
    };work.push(m);
}
fn result(r:&Result<Val,Val>,work:&mut Vec<Mark>){match r{Ok(v)|Err(v)=>value(v,work)}}
fn reaction(r:&Reaction,work:&mut Vec<Mark>){
    match r{
        Reaction::Then{target,fulfilled,rejected}=>{
            work.push(Mark::Promise(*target));
            for name in fulfilled.iter().chain(rejected){work.push(Mark::Function(name.clone()));}
        },
        Reaction::Finally{target,callback}=>{work.push(Mark::Promise(*target));work.push(Mark::Function(callback.clone()));},
        Reaction::Preserve{target,original}=>{work.push(Mark::Promise(*target));result(original,work);},
        Reaction::Aggregate{target,..}=>work.push(Mark::Promise(*target)),
        Reaction::Resume(frame)=>{work.push(Mark::Promise(frame.target));work.push(Mark::Environment(frame.locals));for token in frame.body.iter(){if let Token::Id(name)=token{if name.starts_with("$callback"){work.push(Mark::Function(name.clone()));}}}}
    }
}
impl Runtime{
    pub(super) fn collect_garbage(&mut self,dom:&Dom){
        let mut work=vec![];
        for v in self.vars.values(){value(v,&mut work);}
        // Named declarations are global bindings. Anonymous IDs are unique for the document.
        for name in self.functions.keys().filter(|n|!n.starts_with("$callback")){work.push(Mark::Function(name.clone()));}
        for (_,name) in &self.timers{work.push(Mark::Function(name.clone()));}
        for name in &self.ready_callbacks{work.push(Mark::Function(name.clone()));}
        for &id in &self.fetch_pending{work.push(Mark::Promise(id));}
        for req in &self.fetch_queue{work.push(Mark::Promise(req.id));}
        // Pending promises conservatively remain roots, including pending races.
        for (&id,p) in &self.promises{if p.result.is_none(){work.push(Mark::Promise(id));}}
        for task in &self.microtasks{match task{
            Microtask::Callback(name)=>work.push(Mark::Function(name.clone())),
            Microtask::Reaction(r,v)=>{reaction(r,&mut work);result(v,&mut work);}
        }}
        // The current event implementation stores callback IDs in onclick strings.
        // Include detached DOM nodes: a retained node can be inserted again later.
        if self.functions.keys().any(|n|n.starts_with("$callback")){
            for node in &dom.nodes{
                if let Some(code)=node.attr("onclick"){
                    for name in code.split(|c:char|!(c.is_alphanumeric()||c=='_'||c=='$')){
                        if name.starts_with("$callback")&&self.functions.contains_key(name){work.push(Mark::Function(name.into()));}
                    }
                }
            }
        }
        let mut marked=HashSet::new();
        while let Some(m)=work.pop(){
            if !marked.insert(m.clone()){continue}
            match m{
                Mark::Array(id)=>if let Some(a)=self.arrays.get(&id){for v in a.iter(){value(v,&mut work);}},
                Mark::Object(id)=>if let Some(o)=self.objects.get(&id){for v in o.values(){value(v,&mut work);}if let Some(&p)=self.prototypes.get(&id){work.push(Mark::Object(p));}},
                Mark::Promise(id)=>if let Some(p)=self.promises.get(&id){
                    if let Some(r)=&p.result{result(r,&mut work);}
                    for r in &p.waiting{reaction(r,&mut work);}
                    if let Some(a)=&p.aggregate{for v in a.values.iter().flatten(){value(v,&mut work);}}
                },
                Mark::Function(name)=>if let Some(f)=self.functions.get(&name){
                    if let Some(id)=f.environment{work.push(Mark::Environment(id));}if let Some(id)=f.prototype{work.push(Mark::Object(id));}
                    // Preserve direct references to generated callback IDs in reachable code.
                    for token in f.body.iter(){if let Token::Id(name)=token{if name.starts_with("$callback"){work.push(Mark::Function(name.clone()));}}}
                },
                Mark::Environment(id)=>if let Some(Some(env))=self.environments.get(id){
                    if let Some(parent)=env.parent{work.push(Mark::Environment(parent));}
                    for v in env.vars.values(){value(v,&mut work);}
                }
            }
        }
        self.arrays.retain(|&id,_|marked.contains(&Mark::Array(id)));
        self.objects.retain(|&id,_|marked.contains(&Mark::Object(id)));
        self.prototypes.retain(|&id,_|marked.contains(&Mark::Object(id)));
        self.nonenumerable.retain(|&id,_|marked.contains(&Mark::Object(id)));
        self.promises.retain(|&id,_|marked.contains(&Mark::Promise(id)));
        self.functions.retain(|name,_|marked.contains(&Mark::Function(name.clone())));
        for (id,env) in self.environments.iter_mut().enumerate(){if !marked.contains(&Mark::Environment(id)){*env=None;}}
        while self.environments.last().is_some_and(Option::is_none){self.environments.pop();}
    }
}
