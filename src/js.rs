//! Rowser's bounded, experimental JavaScript subset. No OS, network or storage APIs.
// Unsupported syntax rejects the entire script before committing DOM changes.
use super::{Dom,Kind};
use std::collections::HashMap;
#[derive(Clone,Debug,PartialEq)]
enum Token{Id(String),Str(String),Num(f64),P(char),End}
type R<T>=Result<T,String>;
fn lex(s:&str)->R<Vec<Token>>{
    if s.len()>8192{return Err("script too large".into())}
    let mut it=s.chars().peekable();let mut out=Vec::new();
    while let Some(c)=it.next(){
        if c.is_whitespace(){continue}
        if c=='/'&&it.peek()==Some(&'/'){while let Some(v)=it.next(){if v=='\n'{break}}continue}
        if c=='/'&&it.peek()==Some(&'*'){it.next();let mut closed=false;while let Some(v)=it.next(){if v=='*'&&it.peek()==Some(&'/'){it.next();closed=true;break}}if !closed{return Err("unclosed comment".into())}continue}
        let t=if c=='\''||c=='"'{
            let mut v=String::new();let mut closed=false;
            while let Some(x)=it.next(){if x==c{closed=true;break}if x=='\\'{let y=it.next().ok_or("unfinished escape")?;v.push(match y{'n'=>'\n','r'=>'\r','t'=>'\t','\\'=>'\\','\''=>'\'','"'=>'"',_=>return Err("unsupported escape".into())});}else{v.push(x)}}
            if !closed{return Err("unterminated string".into())}Token::Str(v)
        }else if c.is_ascii_digit(){let mut n=c.to_string();while it.peek().is_some_and(|x|x.is_ascii_digit()||*x=='.'){n.push(it.next().unwrap());}Token::Num(n.parse().map_err(|_|"invalid number")?)
        }else if c.is_alphabetic()||c=='_'||c=='$'{let mut id=c.to_string();while it.peek().is_some_and(|x|x.is_alphanumeric()||*x=='_'||*x=='$'){id.push(it.next().unwrap());}Token::Id(id)
        }else if ";=.+-*/(),".contains(c){Token::P(c)}else{return Err("unsupported token".into())};
        out.push(t);if out.len()>1024{return Err("token limit".into())}
    }
    out.push(Token::End);Ok(out)
}
#[derive(Clone,Debug,PartialEq)]
enum Val{Text(String),Num(f64),Bool(bool),Node(usize),Null}
impl Val{
    fn text(&self)->String{match self{Self::Text(v)=>v.clone(),Self::Num(v)=>v.to_string(),Self::Bool(v)=>v.to_string(),Self::Node(_)=>"[object Element]".into(),Self::Null=>"null".into()}}
    fn number(&self)->R<f64>{match self{Self::Num(v)=>Ok(*v),Self::Bool(v)=>Ok(if *v{1.}else{0.}),Self::Null=>Ok(0.),Self::Text(v)=>v.trim().parse().map_err(|_|"not a number".into()),_=>Err("not a number".into())}}
}
#[derive(Clone,Default)]
pub struct Runtime{vars:HashMap<String,Val>,pub executed:usize,pub skipped:usize,pub log:Vec<String>}
struct Parser<'a>{ts:Vec<Token>,pos:usize,dom:&'a mut Dom,vm:&'a mut Runtime}
impl<'a> Parser<'a>{
    fn peek(&self)->&Token{self.ts.get(self.pos).unwrap_or(&Token::End)}
    fn next(&mut self)->Token{let t=self.peek().clone();self.pos+=1;t}
    fn eat(&mut self,c:char)->bool{if self.peek()==&Token::P(c){self.pos+=1;true}else{false}}
    fn expect(&mut self,c:char)->R<()>{if self.eat(c){Ok(())}else{Err(format!("expected {c}"))}}
    fn id(&mut self)->R<String>{match self.next(){Token::Id(v)=>Ok(v),_=>Err("identifier expected".into())}}
    fn property(&mut self)->R<String>{self.expect('.')?;self.id()}
    fn find(&self,sel:&str)->Option<usize>{
        self.dom.nodes.iter().enumerate().find(|(i,n)|if let Some(id)=sel.strip_prefix('#'){n.attr("id")==Some(id)}else if let Some(class)=sel.strip_prefix('.') {n.attr("class").is_some_and(|s|s.split_whitespace().any(|v|v==class))}else{self.dom.tag(*i)==sel}).map(|(i,_)|i)
    }
    fn document(&mut self,depth:usize)->R<Val>{
        let name=self.property()?;
        match name.as_str(){
            "title"=>Ok(Val::Text(self.dom.title())),
            "body"=>Ok(self.find("body").map(Val::Node).unwrap_or(Val::Null)),
            "getElementById"|"querySelector"=>{self.expect('(')?;let mut s=self.expr(depth+1,0)?.text();self.expect(')')?;if name=="getElementById"{s=format!("#{s}");}Ok(self.find(&s).map(Val::Node).unwrap_or(Val::Null))},
            _=>Err("unsupported document API".into())
        }
    }
    fn read_prop(&self,v:Val,key:&str)->R<Val>{
        match (v,key){(Val::Node(i),"textContent"|"innerText")=>Ok(Val::Text(self.dom.text_content(i))),
            (Val::Node(i),"value")=>Ok(Val::Text(self.dom.nodes[i].attr("value").unwrap_or("").into())),
            (Val::Text(s),"length")=>Ok(Val::Num(s.encode_utf16().count() as f64)),_=>Err("unsupported property".into())}
    }
    fn primary(&mut self,depth:usize)->R<Val>{
        if depth>32{return Err("expression depth".into())}
        let mut v=match self.next(){
            Token::Str(v)=>Val::Text(v),Token::Num(v)=>Val::Num(v),
            Token::Id(s)=>match s.as_str(){"true"=>Val::Bool(true),"false"=>Val::Bool(false),"null"=>Val::Null,"document"=>self.document(depth)?,_=>self.vm.vars.get(&s).cloned().ok_or("unknown variable")?},
            Token::P('(')=>{let v=self.expr(depth+1,0)?;self.expect(')')?;v},
            Token::P('-')=>Val::Num(-self.primary(depth+1)?.number()?),
            _=>return Err("expression expected".into())
        };
        while self.eat('.') {let key=self.id()?;v=self.read_prop(v,&key)?;}
        Ok(v)
    }
    fn expr(&mut self,depth:usize,min:u8)->R<Val>{
        if depth>32{return Err("expression depth".into())}
        let mut lhs=self.primary(depth+1)?;
        loop{
            let (op,prec)=match self.peek(){Token::P(c @ ('+'|'-'))=>(*c,1),Token::P(c @ ('*'|'/'))=>(*c,2),_=>break};
            if prec<min{break}self.next();let rhs=self.expr(depth+1,prec+1)?;
            lhs=if op=='+'&&(matches!(&lhs,Val::Text(_))||matches!(&rhs,Val::Text(_))){
                let a=lhs.text();let b=rhs.text();if a.len()+b.len()>16384{return Err("string limit".into())}Val::Text(a+&b)
            }else{let a=lhs.number()?;let b=rhs.number()?;Val::Num(match op{'+' =>a+b,'-'=>a-b,'*'=>a*b,_=>a/b})};
        }Ok(lhs)
    }
    fn set_node(&mut self,i:usize,key:String,v:Val)->R<()>{
        let text=v.text();if text.len()>16384{return Err("string limit".into())}
        match key.as_str(){
            "textContent"|"innerText"=>self.dom.set_text(i,&text)?,
            "value"=>self.dom.set_attr(i,"value",&text),
            "style"=>return Err("use style.property".into()),
            _=>return Err("unsupported assignment".into())
        }Ok(())
    }
    fn statement(&mut self)->R<()>{
        if self.eat(';'){return Ok(())}
        let head=self.id()?;
        if matches!(head.as_str(),"let"|"const"|"var"){
            let name=self.id()?;self.expect('=')?;let v=self.expr(0,0)?;
            if self.vm.vars.len()>=128&&!self.vm.vars.contains_key(&name){return Err("variable limit".into())}self.vm.vars.insert(name,v);
        }else if head=="console"{
            if self.property()? != "log"{return Err("unsupported console API".into())}
            self.expect('(')?;let text=self.expr(0,0)?.text();self.expect(')')?;
            if self.vm.log.len()<32{self.vm.log.push(text.chars().take(500).collect());}
        }else if head=="document"&&self.ts.get(self.pos+1)==Some(&Token::Id("title".into())){
            self.property()?;self.expect('=')?;let v=self.expr(0,0)?.text();
            self.dom.set_title(&v)?;
        }else if head=="document"||self.peek()==&Token::P('.'){
            let v=if head=="document"{self.document(0)?}else{self.vm.vars.get(&head).cloned().ok_or("unknown variable")?};
            let Val::Node(i)=v else{return Err("element not found".into())};
            let key=self.property()?;
            if key=="style"{
                let name=self.property()?;self.expect('=')?;let value=self.expr(0,0)?.text();
                let prop=match name.as_str(){"color"=>"color","backgroundColor"=>"background-color","fontSize"=>"font-size","display"=>"display","textAlign"=>"text-align","fontWeight"=>"font-weight",_=>return Err("unsupported style property".into())};
                if value.len()>128||value.contains(';')||value.contains('{')||value.contains('}'){return Err("invalid style value".into())}
                let old=self.dom.nodes[i].attr("style").unwrap_or("");let s=format!("{old};{prop}:{value};");if s.len()>4096{return Err("style limit".into())}self.dom.set_attr(i,"style",&s);
            }else{self.expect('=')?;let v=self.expr(0,0)?;self.set_node(i,key,v)?;}
        }else{
            if !self.vm.vars.contains_key(&head){return Err("unknown statement".into())}self.expect('=')?;let v=self.expr(0,0)?;self.vm.vars.insert(head,v);
        }
        if self.peek()!=&Token::End{self.expect(';')?;}Ok(())
    }
}
impl Runtime{
    pub fn run(&mut self,dom:&mut Dom,source:&str)->R<()>{
        let ts=lex(source)?;
        let mut staged=dom.clone();let mut state=self.clone();
        let mut p=Parser{ts,pos:0,dom:&mut staged,vm:&mut state};let mut count=0;
        while p.peek()!=&Token::End{count+=1;if count>128{return Err("statement limit".into())}p.statement()?;}
        state.executed+=1;*dom=staged;*self=state;Ok(())
    }
    pub fn inline_scripts(&mut self,dom:&mut Dom){
        let scripts:Vec<String>=dom.nodes.iter().enumerate().filter(|(i,n)|dom.tag(*i)=="script"&&n.attr("src").is_none()&&matches!(n.attr("type").unwrap_or(""),""|"text/javascript"|"application/javascript")).take(8).map(|(i,_)|dom.text_content(i)).collect();
        for code in scripts{if self.run(dom,&code).is_err(){self.skipped+=1;}}
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test] fn math_dom_and_style(){let mut d=Dom::parse("<title>Old</title><p id='out'>old</p>");let mut vm=Runtime::default();vm.run(&mut d,"let n = 2 + 3 * 4; const el = document.getElementById('out'); el.textContent = 'Answer: ' + n; el.style.color = 'red'; document.title = 'New';").unwrap();assert_eq!(d.title(),"New");let blocks=super::super::layout(&d,&[]);assert_eq!(blocks[0].text,"Answer: 14");assert_eq!(blocks[0].style.color,Some([255,0,0]));}
    #[test] fn rejects_without_mutation(){let mut d=Dom::parse("<p id='x'>old</p>");let mut vm=Runtime::default();assert!(vm.run(&mut d,"document.getElementById('x').textContent = 'new'; fetch('https://example.com');").is_err());assert_eq!(super::super::layout(&d,&[])[0].text,"old");}
    #[test] fn event_state(){let mut d=Dom::parse("<p id='x'>0</p>");let mut vm=Runtime::default();vm.run(&mut d,"let n=0;").unwrap();for _ in 0..2{vm.run(&mut d,"n=n+1;document.querySelector('#x').textContent=n;").unwrap();}assert_eq!(super::super::layout(&d,&[])[0].text,"2");}
}
