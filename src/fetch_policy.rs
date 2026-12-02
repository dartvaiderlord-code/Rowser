//! Bounded Fetch request policy, shared by the interpreter and the Rust HTTP host.
use std::collections::HashMap;
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]
pub enum FetchMethod{#[default] Get,Head}
#[derive(Clone,Debug,Default)]
pub struct FetchRequest{
    pub id:usize,pub target:String,pub method:FetchMethod,
    pub follow_redirects:bool,pub headers:HashMap<String,String>
}
#[derive(Clone,Debug,Default)]
pub struct FetchResponse{
    pub status:u16,pub url:String,pub body:String,
    pub headers:HashMap<String,String>,pub redirected:bool
}
pub const BODY_LIMIT:usize=16384;
pub const REDIRECT_LIMIT:usize=3;
pub fn redirect_status(status:u16)->bool{matches!(status,301|302|303|307|308)}
pub fn response_header(name:&str)->bool{
    matches!(name,"content-type"|"content-length"|"content-language"|"cache-control"|"etag"|"last-modified"|"expires")
}
pub fn request_header(name:&str,value:&str)->bool{
    matches!(name,"accept"|"accept-language"|"cache-control")&&value.len()<=512&&value.bytes().all(|c|(32..=126).contains(&c))
}
pub fn sanitize_response_headers(headers:&mut HashMap<String,String>){
    headers.retain(|name,value|response_header(name)&&value.len()<=1024&&value.bytes().all(|c|(32..=126).contains(&c)));
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test] fn strict_header_allowlist(){
        assert!(request_header("accept","application/json"));
        assert!(request_header("accept-language","ru,en;q=0.8"));
        for name in ["cookie","authorization","host","origin","referer","content-length","x-custom"]{assert!(!request_header(name,"test"));}
        assert!(!request_header("accept","text/plain\r\nCookie: test"));
        assert!(!request_header("accept",&"a".repeat(513)));
        let mut headers=HashMap::from([("content-type".into(),"application/json".into()),("set-cookie".into(),"secret".into()),("etag".into(),"x".repeat(1025))]);
        sanitize_response_headers(&mut headers);assert_eq!(headers.len(),1);
    }
    #[test] fn redirects_only_actual_redirect_statuses(){
        for status in [301,302,303,307,308]{assert!(redirect_status(status))}
        for status in [200,204,300,304,305,306,404]{assert!(!redirect_status(status))}
    }
}
