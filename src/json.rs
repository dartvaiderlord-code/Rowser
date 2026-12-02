//! Bounded native JSON codec for the experimental JavaScript interpreter.
use super::{Val,R,Runtime};
use std::collections::HashMap;

struct Reader<'a>{s:&'a str,pos:usize,count:usize}
impl<'a> Reader<'a>{
    fn peek(&self)->Option<char>{self.s.get(self.pos..)?.chars().next()}
    fn next(&mut self)->Option<char>{let c=self.peek()?;self.pos+=c.len_utf8();Some(c)}
    fn ws(&mut self){while matches!(self.peek(),Some(' '|'\t'|'\n'|'\r')){self.next();}}
    fn eat(&mut self,c:char)->bool{if self.peek()==Some(c){self.next();true}else{false}}
    fn expect(&mut self,c:char)->R<()>{if self.eat(c){Ok(())}else{Err(format!("JSON expected {c}"))}}
    fn hex(&mut self)->R<u16>{let mut n=0u16;for _ in 0..4{let c=self.next().and_then(|c|c.to_digit(16)).ok_or("JSON invalid Unicode escape")?;n=n*16+c as u16;}Ok(n)}
    fn string(&mut self)->R<String>{
        self.expect('"')?;let mut out=String::new();
        loop{let c=self.next().ok_or("JSON unterminated string")?;
            match c{
                '"'=>return Ok(out),
                '\\'=>{let esc=self.next().ok_or("JSON unfinished escape")?;let decoded=match esc{
                    '"'| '\\' | '/' =>esc,'b'=>'\u{8}','f'=>'\u{c}','n'=>'\n','r'=>'\r','t'=>'\t',
                    'u'=>{let h=self.hex()?;let cp=if (0xd800..=0xdbff).contains(&h){self.expect('\\')?;self.expect('u')?;let l=self.hex()?;if !(0xdc00..=0xdfff).contains(&l){return Err("JSON invalid surrogate pair".into())}0x10000+(((h as u32)-0xd800)<<10)+(l as u32-0xdc00)}else{h as u32};char::from_u32(cp).ok_or("JSON invalid scalar")?},
                    _=>return Err("JSON invalid escape".into())
                };out.push(decoded);}
                c if c<'\u{20}'=>return Err("JSON control character".into()),
                c=>out.push(c)
            }
            if out.len()>16384{return Err("JSON string limit".into())}
        }
    }
    fn digits(&mut self)->usize{let start=self.pos;while self.peek().is_some_and(|c|c.is_ascii_digit()){self.next();}self.pos-start}
    fn number(&mut self)->R<Val>{
        let start=self.pos;self.eat('-');
        if !self.eat('0')&&self.digits()==0{return Err("JSON invalid number".into())}
        if self.eat('.')&&self.digits()==0{return Err("JSON invalid fraction".into())}
        if self.eat('e')||self.eat('E'){if !self.eat('+'){self.eat('-');}if self.digits()==0{return Err("JSON invalid exponent".into())}}
        let n=self.s[start..self.pos].parse::<f64>().map_err(|_|"JSON invalid number")?;Ok(Val::Num(n))
    }
    fn literal(&mut self,t:&str,v:Val)->R<Val>{if self.s[self.pos..].starts_with(t){self.pos+=t.len();Ok(v)}else{Err("JSON invalid literal".into())}}
    fn value(&mut self,depth:usize,vm:&mut Runtime)->R<Val>{
        self.ws();self.count+=1;if depth>24||self.count>2048{return Err("JSON complexity limit".into())}
        match self.peek(){
            Some('"')=>Ok(Val::Text(self.string()?)),Some('n')=>self.literal("null",Val::Null),
            Some('t')=>self.literal("true",Val::Bool(true)),Some('f')=>self.literal("false",Val::Bool(false)),
            Some('-'|'0'..='9')=>self.number(),
            Some('[')=>{self.next();self.ws();let mut a=vec![];if !self.eat(']'){loop{if a.len()>=128{return Err("JSON array limit".into())}a.push(self.value(depth+1,vm)?);self.ws();if self.eat(']'){break}self.expect(',')?;}}vm.new_array(a)},
            Some('{')=>{self.next();self.ws();let mut a=HashMap::new();if !self.eat('}'){loop{self.ws();let k=self.string()?;self.ws();self.expect(':')?;let v=self.value(depth+1,vm)?;if a.len()>=128&&!a.contains_key(&k){return Err("JSON object limit".into())}a.insert(k,v);self.ws();if self.eat('}'){break}self.expect(',')?;}}vm.new_object(a)},
            _=>Err("JSON value expected".into())
        }
    }
}
pub(super) fn parse(s:&str,vm:&mut Runtime)->R<Val>{
    if s.len()>32768{return Err("JSON input limit".into())}
    let mut p=Reader{s,pos:0,count:0};let v=p.value(0,vm)?;p.ws();if p.pos!=s.len(){return Err("JSON trailing data".into())}Ok(v)
}
fn push(out:&mut String,s:&str)->R<()>{if out.len()+s.len()>16384{return Err("JSON output limit".into())}out.push_str(s);Ok(())}
fn quote(out:&mut String,s:&str)->R<()>{
    push(out,"\"")?;
    for c in s.chars(){match c{
        '"'=>push(out,"\\\"")?,'\\'=>push(out,"\\\\")?,
        c if c<'\u{20}'=>push(out,&format!("\\u{:04x}",c as u32))?,
        c=>{let mut buf=[0;4];push(out,c.encode_utf8(&mut buf))?;}
    }}push(out,"\"")
}
fn write(out:&mut String,v:&Val,depth:usize,count:&mut usize,vm:&Runtime,active:&mut Vec<(bool,usize)>)->R<()>{
    *count+=1;if depth>24||*count>2048{return Err("JSON complexity limit".into())}
    match v{
        Val::Null|Val::Undefined|Val::Function(_)=>push(out,"null"),
        Val::Bool(v)=>push(out,if *v{"true"}else{"false"}),
        Val::Num(v)=>if v.is_finite(){if *v==0.{push(out,"0")}else{push(out,&v.to_string())}}else{push(out,"null")},
        Val::Text(s)=>quote(out,s),
        Val::Node(_)=>Err("JSON DOM serialization unsupported".into()),
        Val::Promise(_)|Val::Response(_)|Val::Headers(_)|Val::Storage(_)=>push(out,"{}"),
        Val::Array(id)=>{let tag=(false,*id);if active.contains(&tag){return Err("cyclic JSON".into())}active.push(tag);let a=vm.array(*id)?;push(out,"[")?;for (i,v) in a.iter().enumerate(){if i>0{push(out,",")?;}write(out,v,depth+1,count,vm,active)?;}active.pop();push(out,"]")},
        Val::Object(id)=>{let tag=(true,*id);if active.contains(&tag){return Err("cyclic JSON".into())}active.push(tag);let a=vm.object(*id)?;push(out,"{")?;let mut keys:Vec<_>=a.keys().collect();keys.sort();let mut first=true;
            for k in keys{let v=&a[k];if !vm.enumerable(*id,k)||matches!(v,Val::Undefined|Val::Function(_)){continue}if !first{push(out,",")?;}first=false;quote(out,k)?;push(out,":")?;write(out,v,depth+1,count,vm,active)?;}active.pop();push(out,"}")}
    }
}
pub(super) fn stringify(v:&Val,vm:&Runtime)->R<Val>{
    if matches!(v,Val::Undefined|Val::Function(_)){return Ok(Val::Undefined)}
    let mut out=String::new();write(&mut out,v,0,&mut 0,vm,&mut vec![])?;Ok(Val::Text(out))
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test] fn round_trip(){
        let mut vm=Runtime::default();let v=parse(r#"{"a":[1,true,null,"\uD83D\uDE00"],"b":-2.5e2}"#,&mut vm).unwrap();
        let Val::Text(s)=stringify(&v,&vm).unwrap()else{panic!("expected string")};
        let second=parse(&s,&mut vm).unwrap();assert_eq!(stringify(&second,&vm).unwrap(),Val::Text(s.clone()));
        assert!(s.contains('😀'));
    }
    #[test] fn malformed(){
        for s in ["[1,]","{\"a\":1,}","01","1.","1e","true false","\"\\uD800\"","\"a\nb\"","[","{}x"]{assert!(parse(s,&mut Runtime::default()).is_err(),"{s}");}
    }
    #[test] fn limits(){assert!(parse(&format!("{}0{}","[".repeat(26),"]".repeat(26)),&mut Runtime::default()).is_err());assert!(parse(&" ".repeat(32769),&mut Runtime::default()).is_err());}
}
