//! Literal parsing for Rowser's native JavaScript interpreter.
use super::{R,Token};
use std::{iter::Peekable,str::Chars};
type Input<'a>=Peekable<Chars<'a>>;
fn hex(it:&mut Input<'_>,n:usize)->R<u32>{
    let mut v=0;for _ in 0..n{v=v*16+it.next().and_then(|c|c.to_digit(16)).ok_or("invalid hex escape")?;}Ok(v)
}
pub(super) fn string(it:&mut Input<'_>,quote:char)->R<String>{
    let mut out=String::new();
    while let Some(c)=it.next(){
        if c==quote{return Ok(out)}
        if c=='\n'||c=='\r'{return Err("line break in string".into())}
        if c!='\\'{out.push(c);continue}
        match it.next().ok_or("unfinished escape")?{
            'n'=>out.push('\n'),'r'=>out.push('\r'),'t'=>out.push('\t'),
            'b'=>out.push('\u{0008}'),'f'=>out.push('\u{000c}'),'v'=>out.push('\u{000b}'),
            '\n'=>{},'\r'=>{if it.peek()==Some(&'\n'){it.next();}},
            '0' if !it.peek().is_some_and(|c|c.is_ascii_digit())=>out.push('\0'),
            'x'=>out.push(char::from_u32(hex(it,2)?).ok_or("invalid escape")?),
            'u'=>{
                let mut n=if it.peek()==Some(&'{'){
                    it.next();let mut v=0;let mut count=0;
                    loop{let c=it.next().ok_or("unfinished Unicode escape")?;if c=='}'{break}
                        count+=1;if count>6{return Err("Unicode escape limit".into())}
                        v=v*16+c.to_digit(16).ok_or("invalid Unicode escape")?;
                    }if count==0{return Err("empty Unicode escape".into())}v
                }else{hex(it,4)?};
                if (0xd800..=0xdbff).contains(&n){
                    if it.next()!=Some('\\')||it.next()!=Some('u'){return Err("unpaired Unicode surrogate".into())}
                    let low=hex(it,4)?;if !(0xdc00..=0xdfff).contains(&low){return Err("invalid surrogate pair".into())}
                    n=0x10000+((n-0xd800)<<10)+(low-0xdc00);
                }
                out.push(char::from_u32(n).ok_or("invalid Unicode scalar")?);
            },
            c if c.is_ascii_digit()=>return Err("legacy octal escape unsupported".into()),
            c=>out.push(c)
        }
    }Err("unterminated string".into())
}
pub(super) fn number(it:&mut Input<'_>,first:char)->R<Token>{
    if first=='0'{
        let radix=match it.peek(){Some('x'|'X')=>16,Some('b'|'B')=>2,Some('o'|'O')=>8,_=>0};
        if radix!=0{
            it.next();let mut v=0f64;let mut count=0;
            while let Some(d)=it.peek().and_then(|c|c.to_digit(radix)){it.next();v=v*radix as f64+d as f64;count+=1;}
            if count==0||it.peek().is_some_and(|c|c.is_alphanumeric()||*c=='_'||*c=='$'){return Err("invalid radix number".into())}
            return Ok(Token::Num(v))
        }
    }
    let mut text=first.to_string();
    while it.peek().is_some_and(|c|c.is_ascii_digit()){text.push(it.next().unwrap());}
    if first!='.'&&it.peek()==Some(&'.'){
        text.push(it.next().unwrap());
        while it.peek().is_some_and(|c|c.is_ascii_digit()){text.push(it.next().unwrap());}
    }
    if matches!(it.peek(),Some('e'|'E')){
        text.push(it.next().unwrap());
        if matches!(it.peek(),Some('+'|'-')){text.push(it.next().unwrap());}
        let before=text.len();
        while it.peek().is_some_and(|c|c.is_ascii_digit()){text.push(it.next().unwrap());}
        if text.len()==before{return Err("invalid exponent".into())}
    }
    if it.peek().is_some_and(|c|c.is_alphabetic()||*c=='_'||*c=='$'){return Err("invalid numeric suffix".into())}
    Ok(Token::Num(text.parse().map_err(|_|"invalid number")?))
}
pub(super) fn uint32(n:f64)->u32{
    if !n.is_finite()||n==0.{0}else{n.trunc().rem_euclid(4294967296.) as u32}
}
