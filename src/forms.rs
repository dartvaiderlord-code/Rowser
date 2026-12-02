//! Pure GET form preparation. Network/navigation policy is enforced by the browser.
use super::Dom;
use std::collections::HashMap;

#[derive(Debug,PartialEq)]
pub struct Submission{pub action:Option<String>,pub fields:Vec<(String,String)>}

fn typ(d:&Dom,i:usize)->String{
    d.nodes[i].attr("type").unwrap_or(if d.tag(i)=="button"{"submit"}else{"text"}).to_ascii_lowercase()
}
fn submit_button(d:&Dom,i:usize)->bool{
    matches!(d.tag(i),"input"|"button")&&typ(d,i)=="submit"
}
fn control(d:&Dom,i:usize)->bool{
    matches!(d.tag(i),"input"|"button"|"textarea"|"select")
}
fn crlf(s:&str)->String{
    let mut result=String::new();let mut chars=s.chars().peekable();
    while let Some(c)=chars.next(){
        if c=='\r'{if chars.peek()==Some(&'\n'){chars.next();}result.push_str("\r\n");}
        else if c=='\n'{result.push_str("\r\n");}else{result.push(c);}
    }result
}
pub fn prepare(d:&Dom,clicked:usize,values:&HashMap<usize,String>)->Result<Submission,String>{
    if clicked>=d.nodes.len()||!d.connected(clicked)||!control(d,clicked)||d.control_disabled(clicked){return Err("Invalid or disabled form control".into())}
    let form=d.owner_form(clicked).ok_or("Input is not inside a form")?;
    let f=&d.nodes[form];let order=d.document_order();
    let submitter=if submit_button(d,clicked){Some(clicked)}
    else if d.tag(clicked)=="input"&&matches!(typ(d,clicked).as_str(),"text"|"search"|"email"|"url"|"tel"|"number"){
        order.iter().copied().find(|&i|submit_button(d,i)&&d.owner_form(i)==Some(form)&&!d.control_disabled(i))
    }else{return Err("Control cannot submit a form".into())};
    let override_attr=|k:&str|submitter.and_then(|i|d.nodes[i].attr(k));
    let method=override_attr("formmethod").or(f.attr("method")).unwrap_or("get");
    if !method.eq_ignore_ascii_case("get"){return Err("Only GET forms are supported; do not enter sensitive data".into())}
    let action=override_attr("formaction").or(f.attr("action")).filter(|s|!s.trim().is_empty()).map(str::to_owned);
    let mut fields=vec![];let mut bytes=0usize;
    for i in order{
        if !control(d,i)||d.owner_form(i)!=Some(form)||d.control_disabled(i){continue}
        let n=&d.nodes[i];let tag=d.tag(i);let t=typ(d,i);
        // Fail closed on sensitive controls, even when not currently populated.
        if tag=="input"&&matches!(t.as_str(),"password"|"file"){return Err("Sensitive and file forms are not supported".into())}
        let Some(name)=n.attr("name").filter(|s|!s.is_empty())else{continue};
        let value=match tag{
            "select"=>{
                if n.attr("multiple").is_some(){return Err("Multiple select is not supported".into())}
                let opts=d.select_options(i);if opts.is_empty(){continue}
                if let Some(v)=values.get(&i).filter(|v|opts.iter().any(|o|o.0==**v)){v.clone()}
                else{opts.iter().rev().find(|o|o.2).unwrap_or(&opts[0]).0.clone()}
            },
            "textarea"=>values.get(&i).cloned().unwrap_or_else(||d.text_content(i)),
            "button"=>{
                if Some(i)!=submitter||t!="submit"{continue}n.attr("value").unwrap_or("").into()
            },
            "input"=>match t.as_str(){
                "submit"=>{if Some(i)!=submitter{continue}n.attr("value").unwrap_or("").into()},
                "checkbox"=>{if !values.get(&i).map(|v|v=="1").unwrap_or(n.attr("checked").is_some()){continue}n.attr("value").unwrap_or("on").into()},
                // These types cannot yet be edited in Rowser. Reject a named one
                // rather than silently sending a different form from the user.
                "radio"|"image"|"range"|"color"|"date"|"datetime-local"|"month"|"week"|"time"=>return Err("Unsupported form field type".into()),
                "button"|"reset"=>continue,
                "hidden"=>n.attr("value").unwrap_or("").into(),
                _=>values.get(&i).cloned().or_else(||n.attr("value").map(str::to_owned)).unwrap_or_default()
            },
            _=>continue
        };
        if fields.len()>=128||name.len()>4096||value.len()>16384{return Err("Form field limit".into())}
        let name=crlf(name);let value=crlf(&value);bytes+=name.len()+value.len();
        if bytes>8192{return Err("Form data too large".into())}
        fields.push((name,value));
    }
    Ok(Submission{action,fields})
}

#[cfg(test)]
mod tests{
    use super::*;
    fn id(d:&Dom,name:&str)->usize{d.document_order().into_iter().find(|&i|d.nodes[i].attr("id")==Some(name)).unwrap()}
    #[test] fn successful_controls_and_order(){
        let mut d=Dom::parse("<form id='f' action='/search'><input id='q' name='q' value='old'><input name='token' type='hidden' value='T'><fieldset disabled><legend><input name='legend' value='yes'></legend><input name='disabled' value='no'></fieldset><input id='gone' name='gone' value='no'><input id='c' name='check' type='checkbox' checked><input name='unchecked' type='checkbox'><textarea name='note'>a\nb</textarea><select name='lang'><option value='ru'>RU<option value='en' selected>EN</select><button id='go' name='submit' value='1'>Go</button><button name='other' value='2'>Other</button><button type='button' name='not-submit'>X</button></form><input form='f' name='external' value='E'>");
        let q=id(&d,"q");let gone=id(&d,"gone");let c=id(&d,"c");d.remove_node(gone).unwrap();
        let values=HashMap::from([(q,"Привет мир".into()),(c,"1".into())]);
        let sub=prepare(&d,q,&values).unwrap();
        assert_eq!(sub.action,Some("/search".into()));
        assert_eq!(sub.fields,vec![("q".into(),"Привет мир".into()),("token".into(),"T".into()),("legend".into(),"yes".into()),("check".into(),"on".into()),("note".into(),"a\r\nb".into()),("lang".into(),"en".into()),("submit".into(),"1".into()),("external".into(),"E".into())]);
    }
    #[test] fn submitter_and_policy(){
        let d=Dom::parse("<form action='/default'><input id='q' name='q' formaction='/ignored'><button id='a' disabled formaction='/disabled'>Disabled</button><button id='b' formaction='/next'>Next</button><button id='c' formmethod='post'>POST</button><button id='empty' formaction=''>Empty</button></form>");
        assert_eq!(prepare(&d,id(&d,"q"),&HashMap::new()).unwrap().action,Some("/next".into()));
        assert!(prepare(&d,id(&d,"a"),&HashMap::new()).is_err());
        assert!(prepare(&d,id(&d,"c"),&HashMap::new()).is_err());
        assert_eq!(prepare(&d,id(&d,"empty"),&HashMap::new()).unwrap().action,None);
        let d=Dom::parse("<form><input id='q' name='q'><input type='password' name='secret'><button>Go</button></form>");
        assert!(prepare(&d,id(&d,"q"),&HashMap::new()).is_err());
    }
    #[test] fn select_validation_and_detached_form(){
        let mut d=Dom::parse("<form id='f'><select id='s' name='s'><option value='a' selected>A<option value='b' selected>B<optgroup disabled><option value='x'>X</optgroup></select><button id='go'>Go</button></form><input id='outside' name='o' form='f'>");
        let s=id(&d,"s");let go=id(&d,"go");let outside=id(&d,"outside");let f=id(&d,"f");
        let sub=prepare(&d,go,&HashMap::from([(s,"x".into())])).unwrap();
        assert_eq!(sub.fields[0],("s".into(),"b".into()));
        d.remove_node(f).unwrap();assert_eq!(d.owner_form(outside),None);
        assert!(prepare(&d,go,&HashMap::new()).is_err());
    }
}
