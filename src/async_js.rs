//! Resumable async-function subset. Continuations own tokens and an environment ID;
//! no native stack or parser references survive suspension.
use super::{Parser,Token,Val,R,Flow,Reaction,Microtask};
use std::sync::Arc;

#[derive(Clone)]
pub(super) enum AwaitDestination{Discard,Declare(String),Assign(String),Return}
#[derive(Clone)]
pub(super) struct AsyncFrame{
    pub target:usize,pub locals:usize,pub body:Arc<Vec<Token>>,pub pos:usize,
    pub destination:AwaitDestination
}
enum Step{Complete(Val),Suspend(Val,AwaitDestination,usize)}
impl Parser<'_>{
    // Consume only these whole-statement forms:
    // await expr; let x=await expr; x=await expr; return await expr;
    fn await_statement(&mut self)->R<Option<(Val,AwaitDestination)>>{
        let at=|n:usize|self.ts.get(self.pos+n).unwrap_or(&Token::End);
        let is_await=|t:&Token|matches!(t,Token::Id(s) if s=="await");
        let header=match (at(0),at(1),at(2),at(3)){
            (Token::Id(s),_,_,_) if s=="await"=>Some((1,AwaitDestination::Discard)),
            (Token::Id(s),t,_,_) if s=="return"&&is_await(t)=>Some((2,AwaitDestination::Return)),
            (Token::Id(s),Token::Id(n),Token::P('='),t) if matches!(s.as_str(),"let"|"const"|"var")&&is_await(t)=>Some((4,AwaitDestination::Declare(n.clone()))),
            (Token::Id(n),Token::P('='),t,_) if is_await(t)=>Some((3,AwaitDestination::Assign(n.clone()))),
            _=>None
        };
        let Some((count,destination))=header else{return Ok(None)};
        self.pos+=count;
        let value=self.expr(0,0)?;
        if self.peek()!=&Token::End{self.expect(';')?;}
        Ok(Some((value,destination)))
    }
    fn async_step(&mut self)->R<Step>{
        while self.peek()!=&Token::End&&self.returned.is_none(){
            self.tick()?;
            if let Some((value,destination))=self.await_statement()?{
                return Ok(Step::Suspend(value,destination,self.pos))
            }
            self.statement()?;
            if self.flow!=Flow::Normal{return Err("invalid async function control flow".into())}
        }
        Ok(Step::Complete(self.returned.take().unwrap_or(Val::Undefined)))
    }
    pub(super) fn resume_async(&mut self,mut frame:AsyncFrame,input:Option<Result<Val,Val>>)->R<()>{
        self.tick()?;
        if self.depth>=20{return Err("async call depth".into())}
        if self.vm.environments.get(frame.locals).and_then(Option::as_ref).is_none(){return Err("missing async environment".into())}
        // Every continuation executes at a fresh checkpoint on the current transaction.
        let outcome={
            let mut p=Parser{ts:frame.body.as_ref().clone(),pos:frame.pos,dom:&mut *self.dom,vm:&mut *self.vm,locals:Some(frame.locals),returned:None,depth:self.depth+1,loop_depth:0,flow:Flow::Normal,in_function:true};
            match input{
                Some(Err(value))=>{p.vm.thrown=Some(value);Err("async await rejected".into())},
                Some(Ok(value))=>match &frame.destination{
                    AwaitDestination::Return=>Ok(Step::Complete(value)),
                    AwaitDestination::Discard=>p.async_step(),
                    AwaitDestination::Declare(name)=>p.assign(name.clone(),value,true).and_then(|_|p.async_step()),
                    AwaitDestination::Assign(name)=>p.assign(name.clone(),value,false).and_then(|_|p.async_step())
                },
                None=>p.async_step()
            }
        };
        match outcome{
            Ok(Step::Suspend(value,destination,pos))=>{
                frame.pos=pos;frame.destination=destination;
                let target=frame.target;
                let reaction=Reaction::Resume(frame);
                if let Val::Promise(source)=value{
                    if source==target{
                        self.vm.enqueue(Microtask::Reaction(reaction,Err(Val::Text("async Promise cycle".into()))))?;
                    }else{self.vm.attach_reaction(source,reaction)?;}
                }else{
                    // Even a primitive or already-settled Promise resumes asynchronously.
                    self.vm.enqueue(Microtask::Reaction(reaction,Ok(value)))?;
                }
                return Ok(())
            },
            Ok(Step::Complete(value))=>self.vm.resolve_promise(frame.target,value)?,
            Err(e)=>if let Some(value)=self.vm.thrown.take(){self.vm.settle_promise(frame.target,Err(value))?;}else{return Err(e)}
        }
        if self.vm.environments[frame.locals].as_ref().is_some_and(|e|!e.captured){self.vm.environments[frame.locals]=None;}
        Ok(())
    }
}
