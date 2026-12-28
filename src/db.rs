use super::*;
use bytes::BytesMut;
use tokio_postgres::types::{Format, IsNull, ToSql, Type, to_sql_checked};

// 让 PostgreSQL 按语句推断目标列的类型。值均以独立的绑定参数发送。
#[derive(Clone, Debug, PartialEq)]
pub struct V(Option<String>);
impl<T: ToString> From<T> for V {
    fn from(v: T) -> Self {
        Self(Some(v.to_string()))
    }
}
impl ToSql for V {
    fn to_sql(
        &self,
        _: &Type,
        out: &mut BytesMut,
    ) -> std::result::Result<IsNull, Box<dyn std::error::Error + Sync + Send>> {
        if let Some(v) = &self.0 {
            out.extend_from_slice(v.as_bytes());
            Ok(IsNull::No)
        } else {
            Ok(IsNull::Yes)
        }
    }
    fn accepts(_: &Type) -> bool {
        true
    }
    fn encode_format(&self, _: &Type) -> Format {
        Format::Text
    }
    to_sql_checked!();
}
pub fn val(j: &J) -> V {
    match j {
        J::Null => V(None),
        J::Bool(v) => i32::from(*v).into(),
        J::String(s) => s.into(),
        _ => j.to_string().into(),
    }
}
fn params(values: &[V]) -> Vec<&(dyn ToSql + Sync)> {
    values.iter().map(|v| v as &(dyn ToSql + Sync)).collect()
}
// SQL 片段只来自固定列清单及代码常量，所有筛选值都经参数绑定。
fn bind_sql(template: &str) -> String {
    let mut parts = template.split('?');
    let mut sql = parts.next().unwrap_or_default().to_owned();
    for (i, part) in parts.enumerate() {
        sql.push('$');
        sql.push_str(&(i + 1).to_string());
        sql.push_str(part);
    }
    sql
}
pub async fn rows(c: &mut Conn, sql: &str, args: Vec<V>) -> Result<Vec<J>> {
    let stmt = format!("SELECT to_jsonb(item) FROM ({}) AS item", bind_sql(sql));
    let data = c.query(&stmt, &params(&args)).await?;
    Ok(data.into_iter().map(|row| row.get(0)).collect())
}
pub async fn first(c: &mut Conn, sql: &str, args: Vec<V>) -> Result<Option<J>> {
    Ok(rows(c, sql, args).await?.into_iter().next())
}
pub async fn one(c: &mut Conn, sql: &str, args: Vec<V>) -> Result<J> {
    first(c, sql, args).await?.ok_or_else(missing)
}
pub async fn exists(c: &mut Conn, sql: &str, args: Vec<V>) -> Result<bool> {
    let stmt = format!("SELECT EXISTS ({})", bind_sql(sql));
    Ok(c.query_one(&stmt, &params(&args)).await?.get(0))
}
pub async fn scalar(c: &mut Conn, sql: &str, args: Vec<V>) -> Result<u64> {
    let n: i64 = c
        .query_one(&bind_sql(sql), &params(&args))
        .await?
        .try_get(0)?;
    n.try_into().map_err(problem)
}
pub async fn run(c: &mut Conn, sql: &str, args: Vec<V>) -> Result<u64> {
    Ok(c.execute(&bind_sql(sql), &params(&args)).await?)
}
pub async fn begin(c: &mut Conn) -> Result<()> {
    c.batch_execute("BEGIN").await?;
    Ok(())
}
pub async fn finish<T>(c: &mut Conn, out: Result<T>) -> Result<T> {
    c.batch_execute(if out.is_ok() { "COMMIT" } else { "ROLLBACK" })
        .await?;
    out
}
pub fn fields<'a>(data: &J, allowed: &'a str) -> Vec<&'a str> {
    allowed
        .split_whitespace()
        .filter(|&key| data.get(key).is_some())
        .collect()
}
pub async fn insert(c: &mut Conn, table: &str, data: &J, allowed: &str) -> Result<u64> {
    let names = fields(data, allowed);
    if names.is_empty() {
        return Err(bad("缺少需要保存的数据"));
    }
    let sql = format!(
        "INSERT INTO \"{table}\" (\"{}\") VALUES ({}) RETURNING id",
        names.join("\",\""),
        vec!["?"; names.len()].join(",")
    );
    let values = names.iter().map(|k| val(&data[*k])).collect::<Vec<_>>();
    scalar(c, &sql, values).await
}
pub async fn update(c: &mut Conn, table: &str, n: u64, data: &J, allowed: &str) -> Result<()> {
    let names = fields(data, allowed);
    if names.is_empty() {
        return Err(bad("没有可更新的字段"));
    }
    let sets = names
        .iter()
        .map(|k| format!("\"{k}\"=?"))
        .collect::<Vec<_>>()
        .join(",");
    let mut args = names.iter().map(|k| val(&data[*k])).collect::<Vec<_>>();
    args.push(n.into());
    let count = run(
        c,
        &format!("UPDATE \"{table}\" SET {sets} WHERE id=?"),
        args,
    )
    .await?;
    if count == 0
        && !exists(
            c,
            &format!("SELECT id FROM \"{table}\" WHERE id=?"),
            vec![n.into()],
        )
        .await?
    {
        return Err(missing());
    }
    Ok(())
}
pub async fn remove(c: &mut Conn, table: &str, n: u64) -> Reply {
    // 业务删除由上层事务控制。恢复时只操作选定的表，避免级联清空未导入的数据。
    let related: &[&str] = match table {
        "邮件分发组" => &["DELETE FROM 分发组成员 WHERE 分发组id=?"],
        "域名控制规则" => &["DELETE FROM 域名列表 WHERE 规则id=?"],
        "邮箱账号黑白名单规则" => &["DELETE FROM 邮箱账号列表 WHERE 规则id=?"],
        "部门" => &["DELETE FROM 用户组部门 WHERE 部门id=?"],
        "用户对象" => &["DELETE FROM 邮箱别名 WHERE 用户id=?"],
        "用户组对象" => &[
            "DELETE FROM 用户组成员 WHERE 用户组id=?",
            "DELETE FROM 用户组部门 WHERE 用户组id=?",
            "DELETE FROM 用户组隔离规则 WHERE 源用户组id=?",
            "DELETE FROM 用户组隔离规则 WHERE 目标用户组id=?",
        ],
        "邮箱账号凭证" => &[
            "DELETE FROM 邮箱密码历史 WHERE 账号id=?",
            "DELETE FROM 邮箱登录日志 WHERE 账号id=?",
            "UPDATE 邮件收发记录 SET 账号id=NULL WHERE 账号id=?",
        ],
        _ => &[],
    };
    for sql in related {
        run(c, sql, vec![n.into()]).await?;
    }

    if run(
        c,
        &format!("DELETE FROM \"{table}\" WHERE id=?"),
        vec![n.into()],
    )
    .await?
        == 0
    {
        return Err(missing());
    }
    done()
}

#[derive(Default)]
pub struct Filter {
    clauses: Vec<String>,
    args: Vec<V>,
}
impl Filter {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn add(&mut self, expr: &str, arg: impl Into<V>) {
        self.clauses.push(expr.to_owned());
        self.args.push(arg.into());
    }
    pub fn by(&mut self, q: &Params, cols: &str, like: bool) {
        for field in cols.split_whitespace() {
            if let Some(v) = q.get(field).filter(|x| !x.is_empty()) {
                if like {
                    self.add(&format!("\"{field}\" ILIKE ?"), format!("%{v}%"))
                } else {
                    self.add(&format!("\"{field}\"=?"), v.as_str())
                }
            }
        }
    }
    pub fn condition(&self) -> String {
        if self.clauses.is_empty() {
            "TRUE".into()
        } else {
            self.clauses.join(" AND ")
        }
    }
    pub async fn list(
        &self,
        c: &mut Conn,
        q: &Params,
        source: &str,
        cols: &str,
        order: &str,
    ) -> Result<J> {
        let page = integer(q, "page", 1, 1_000_000)?;
        let size = integer(q, "page_size", 20, 100)?;
        let cond = self.condition();
        let count = scalar(
            c,
            &format!("SELECT COUNT(*) FROM {source} WHERE {cond}"),
            self.args.clone(),
        )
        .await?;
        let sql = format!(
            "SELECT {cols} FROM {source} WHERE {cond} ORDER BY {order} LIMIT {size} OFFSET {}",
            (page - 1) * size
        );
        let data = rows(c, &sql, self.args.clone()).await?;
        Ok(
            json!({"code":200,"message":"success","data":data,"page":page,"page_size":size,"total":count}),
        )
    }
}
pub fn integer(q: &Params, k: &str, default: u64, max: u64) -> Result<u64> {
    match q.get(k).filter(|v| !v.is_empty()) {
        None => Ok(default),
        Some(s) => id(s).and_then(|v| {
            if v <= max {
                Ok(v)
            } else {
                Err(bad(format!("{k} 超出允许范围")))
            }
        }),
    }
}
pub fn positive(j: &J, k: &str) -> Result<u64> {
    j[k].as_u64()
        .filter(|n| *n > 0)
        .ok_or_else(|| bad(format!("{k} 必须为正整数")))
}
pub fn ids(j: &J, k: &str) -> Result<Vec<u64>> {
    let a = j[k].as_array().ok_or_else(|| bad(format!("请选择{k}")))?;
    let mut data = vec![];
    for item in a {
        let n = item
            .as_u64()
            .filter(|n| *n > 0)
            .ok_or_else(|| bad("无效的记录编号"))?;
        if !data.contains(&n) {
            data.push(n)
        }
    }
    Ok(data)
}
pub fn valid_email(addr: &str) -> bool {
    let Some((name, domain)) = addr.split_once('@') else {
        return false;
    };
    !name.is_empty()
        && name.len() <= 64
        && !name.starts_with('.')
        && !name.ends_with('.')
        && !name.contains("..")
        && name
            .bytes()
            .all(|x| x.is_ascii_alphanumeric() || b"._+-".contains(&x))
        && valid_domain(domain)
}
pub fn valid_domain(domain: &str) -> bool {
    domain.len() <= 253
        && domain.contains('.')
        && domain.split('.').all(|label| {
            !label.is_empty()
                && label.len() <= 63
                && !label.starts_with('-')
                && !label.ends_with('-')
                && label
                    .bytes()
                    .all(|x| x.is_ascii_alphanumeric() || x == b'-')
        })
}

impl Filter {
    pub fn into_args(self) -> Vec<V> {
        self.args
    }
}
pub async fn distribution(c: &mut Conn, table: &str, field: &str) -> Result<J> {
    let data = rows(
        c,
        &format!("SELECT \"{field}\" kind,COUNT(*) n FROM \"{table}\" GROUP BY \"{field}\""),
        vec![],
    )
    .await?;
    let mut out = json!({});
    for d in data {
        out[text(&d, "kind")] = d["n"].clone();
    }
    Ok(out)
}
