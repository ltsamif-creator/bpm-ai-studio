use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;
use tracing::{debug, info};

pub struct KnowledgeBase {
    articles: Vec<KnowledgeArticle>,
}

#[derive(Debug, Clone)]
pub struct KnowledgeArticle {
    id: String,
    title: String,
    tags: Vec<String>,
    audience: Vec<String>,
    content: String,
    file_path: String,
}

impl KnowledgeBase {
    pub fn new(articles_dir: &str) -> Self {
        let mut articles = Vec::new();
        let dir = Path::new(articles_dir);

        if dir.exists() && dir.is_dir() {
            if let Ok(entries) = std::fs::read_dir(dir) {
                for entry in entries.flatten() {
                    let path = entry.path();
                    if path.extension().is_some_and(|e| e == "md") {
                        if let Some(article) = Self::parse_article(&path) {
                            articles.push(article);
                        }
                    }
                }
            }
        }

        info!(
            "Knowledge base loaded: {} articles from {}",
            articles.len(),
            articles_dir
        );
        Self { articles }
    }

    fn parse_article(path: &Path) -> Option<KnowledgeArticle> {
        let content = std::fs::read_to_string(path).ok()?;
        let file_path = path.to_string_lossy().to_string();

        // Parse YAML frontmatter between --- markers
        let (frontmatter, body) = Self::extract_frontmatter(&content);

        let file_stem = path.file_stem()?.to_string_lossy().to_string();

        let id = frontmatter
            .get("id")
            .cloned()
            .unwrap_or_else(|| file_stem.clone());

        let title = frontmatter
            .get("title")
            .cloned()
            .unwrap_or_else(|| id.clone());

        let tags = Self::parse_csv_list(frontmatter.get("tags"));
        let audience = Self::parse_csv_list(frontmatter.get("audience"));

        Some(KnowledgeArticle {
            id,
            title,
            tags,
            audience,
            content: body.trim().to_string(),
            file_path,
        })
    }

    /// Выделяет YAML frontmatter между маркерами `---` и тело статьи.
    /// Поддерживает переводы строк LF/CRLF, BOM в начале файла и пустой frontmatter;
    /// некорректные или обрезанные файлы не приводят к панике.
    fn extract_frontmatter(content: &str) -> (HashMap<String, String>, String) {
        let mut map = HashMap::new();
        let content = content.strip_prefix('\u{feff}').unwrap_or(content);
        let Some(rest) = content
            .strip_prefix("---\n")
            .or_else(|| content.strip_prefix("---\r\n"))
        else {
            return (map, content.to_string());
        };

        let mut offset = 0usize;
        let mut closing: Option<(usize, usize)> = None; // (конец frontmatter, начало тела)
        for line in rest.split_inclusive('\n') {
            let line_body = line.trim_end_matches(['\r', '\n']);
            if line_body == "---" {
                closing = Some((offset, offset + line.len()));
                break;
            }
            offset += line.len();
        }

        let Some((fm_end, body_start)) = closing else {
            return (map, rest.to_string());
        };

        let fm_section = &rest[..fm_end];
        let body = &rest[body_start..];

        for line in fm_section.lines() {
            if let Some((key, value)) = line.split_once(':') {
                map.insert(
                    key.trim().to_string(),
                    value.trim().trim_matches('"').to_string(),
                );
            }
        }

        (map, body.to_string())
    }

    fn parse_csv_list(value: Option<&String>) -> Vec<String> {
        match value {
            Some(v) if v.starts_with('[') && v.ends_with(']') => {
                let inner = &v[1..v.len() - 1];
                inner
                    .split(',')
                    .map(|s| s.trim().trim_matches('"').to_string())
                    .filter(|s| !s.is_empty())
                    .collect()
            }
            Some(v) => v
                .split(',')
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect(),
            None => Vec::new(),
        }
    }

    /// Поиск статей по запросу. Возвращает отсортированные по релевантности результаты.
    pub fn search(&self, query: &str, limit: Option<usize>) -> Vec<SearchResult> {
        let query_lower = query.to_lowercase();
        let query_terms: Vec<&str> = query_lower
            .split_whitespace()
            .filter(|t| !t.is_empty())
            .collect();

        if query_terms.is_empty() {
            return Vec::new();
        }

        let mut results: Vec<SearchResult> = self
            .articles
            .iter()
            .filter_map(|article| {
                let score = Self::score_article(article, &query_terms, &query_lower);
                if score > 0.0 {
                    Some(SearchResult {
                        id: article.id.clone(),
                        title: article.title.clone(),
                        tags: article.tags.clone(),
                        audience: article.audience.clone(),
                        excerpt: Self::make_excerpt(&article.content, &query_terms),
                        score,
                        file: article.file_path.clone(),
                        file_path: article.file_path.clone(),
                    })
                } else {
                    None
                }
            })
            .collect();

        results.sort_by(|a, b| {
            b.score
                .partial_cmp(&a.score)
                .unwrap_or(std::cmp::Ordering::Equal)
        });

        if let Some(limit) = limit {
            results.truncate(limit);
        }

        results
    }

    fn score_article(article: &KnowledgeArticle, query_terms: &[&str], query_lower: &str) -> f64 {
        let mut score: f64 = 0.0;

        let title_lower = article.title.to_lowercase();
        let content_lower = article.content.to_lowercase();
        let tags_joined = article.tags.join(" ").to_lowercase();

        // Точное совпадение запроса в заголовке — высокий вес
        if title_lower.contains(query_lower) {
            score += 10.0;
        }

        // Точное совпадение запроса в тегах
        if tags_joined.contains(query_lower) {
            score += 5.0;
        }

        // Совпадение отдельных терминов
        for term in query_terms {
            if title_lower.contains(term) {
                score += 3.0;
            }
            if tags_joined.contains(term) {
                score += 2.0;
            }
            if content_lower.contains(term) {
                score += 1.0;
            }
        }

        // Бонус за совпадение audience (полезно для фильтрации, но не для скоринга)
        // Не добавляем очки за audience, так как это фильтр, а не релевантность

        score
    }

    fn make_excerpt(content: &str, query_terms: &[&str]) -> String {
        // Ищем вхождение терминов в нижнем регистре, сохраняя карту обратно к
        // исходным символам: срезы строк делаем только по индексам символов,
        // чтобы не разорвать многобайтовый UTF-8 (кириллица и другие алфавиты).
        let original_chars: Vec<char> = content.chars().collect();
        let mut lower = String::new();
        let mut lower_to_original: Vec<usize> = Vec::new();
        for (original_idx, ch) in original_chars.iter().enumerate() {
            for lower_ch in ch.to_lowercase() {
                lower.push(lower_ch);
                lower_to_original.push(original_idx);
            }
        }

        let mut best: Option<(usize, usize)> = None; // (индекс символа в lower, длина термина в символах)
        for term in query_terms {
            if term.is_empty() {
                continue;
            }
            if let Some(byte_pos) = lower.find(term) {
                let lower_char_idx = lower[..byte_pos].chars().count();
                if best.is_none_or(|(bp, _)| lower_char_idx < bp) {
                    best = Some((lower_char_idx, term.chars().count()));
                }
            }
        }

        const CONTEXT_CHARS: usize = 120;

        match best {
            Some((lower_start, term_chars)) => {
                let original_start = lower_to_original.get(lower_start).copied().unwrap_or(0);
                let original_end = lower_to_original
                    .get(lower_start + term_chars)
                    .copied()
                    .unwrap_or(original_chars.len());
                let start = original_start.saturating_sub(CONTEXT_CHARS);
                let end = (original_end + CONTEXT_CHARS).min(original_chars.len());
                let excerpt: String = original_chars[start..end].iter().collect();
                if start > 0 && end < original_chars.len() {
                    format!("...{}...", excerpt)
                } else if start > 0 {
                    format!("...{}", excerpt)
                } else if end < original_chars.len() {
                    format!("{}...", excerpt)
                } else {
                    excerpt
                }
            }
            None => {
                // Вернем начало статьи
                let end = 200.min(original_chars.len());
                let excerpt: String = original_chars[..end].iter().collect();
                if end < original_chars.len() {
                    format!("{}...", excerpt)
                } else {
                    excerpt
                }
            }
        }
    }

    pub fn get_article_by_id(&self, id: &str) -> Option<&KnowledgeArticle> {
        self.articles.iter().find(|a| a.id == id)
    }

    pub fn all_articles(&self) -> &[KnowledgeArticle] {
        &self.articles
    }
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct SearchResult {
    id: String,
    title: String,
    tags: Vec<String>,
    audience: Vec<String>,
    excerpt: String,
    score: f64,
    /// Путь к файлу статьи — каноничное поле контракта `knowledge_base.search`.
    file: String,
    /// Дублирующее поле для обратной совместимости с ранними клиентами.
    file_path: String,
}

#[derive(Clone)]
pub struct KnowledgeHandlers {
    kb: Arc<KnowledgeBase>,
}

impl KnowledgeHandlers {
    pub fn new(articles_dir: &str) -> Self {
        Self {
            kb: Arc::new(KnowledgeBase::new(articles_dir)),
        }
    }

    pub async fn search(&self, args: Value) -> Result<Value, Value> {
        let query = args
            .get("query")
            .and_then(|v| v.as_str())
            .ok_or_else(|| json!({ "code": -32602, "message": "Missing 'query'" }))?;

        let limit = args
            .get("limit")
            .and_then(|v| v.as_u64())
            .map(|v| v as usize);

        let results = self.kb.search(query, limit);

        debug!(
            "knowledge_base.search: query='{}' results={}",
            query,
            results.len()
        );

        Ok(json!({
            "results": results,
            "query": query,
            "count": results.len()
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn make_excerpt_handles_cyrillic_boundaries() {
        // Кириллица занимает по 2 байта на символ: срез по байтовому смещению
        // в середине слова ранее приводил к панике.
        let content = format!(
            "{}узкие места и потери{}",
            "Процессный подход к управлению организацией. ".repeat(6),
            " в деятельности подразделений и на стыках между отделами.".repeat(6)
        );
        let excerpt = KnowledgeBase::make_excerpt(&content, &["узкие места"]);
        assert!(excerpt.contains("узкие места"));
        assert!(excerpt.starts_with("..."));
        assert!(excerpt.ends_with("..."));
        // Проверяем, что результат — корректный UTF-8 и не превышает разумный размер.
        assert!(excerpt.chars().count() <= 2 * 120 + "узкие места".chars().count() + 8);
    }

    #[test]
    fn make_excerpt_handles_uppercase_and_no_match() {
        let content = "Начало статьи про управление процессами. ".repeat(10);
        let fallback = KnowledgeBase::make_excerpt(&content, &["отсутствующий термин"]);
        assert!(fallback.ends_with("..."));
        assert!(fallback.chars().count() <= 203);

        let found = KnowledgeBase::make_excerpt(&content, &["управление процессами"]);
        assert!(found.contains("управление процессами"));
    }

    #[test]
    fn make_excerpt_works_for_non_cyrillic_unicode() {
        let content = "İstanbul iş süreçleri yönetimi ".repeat(20) + "darboğaz analizi";
        let excerpt = KnowledgeBase::make_excerpt(&content, &["darboğaz"]);
        assert!(excerpt.contains("darboğaz"));
    }

    #[test]
    fn extract_frontmatter_handles_lf_crlf_bom_and_truncated_files() {
        let lf = "---\nid: a\ntitle: \"Процесс\"\ntags: [bpmn, cbok]\n---\nТекст статьи";
        let (fm, body) = KnowledgeBase::extract_frontmatter(lf);
        assert_eq!(fm.get("id").map(String::as_str), Some("a"));
        assert_eq!(fm.get("title").map(String::as_str), Some("Процесс"));
        assert_eq!(body, "Текст статьи");

        let crlf = "---\r\nid: b\r\ntitle: Процесс\r\n---\r\nТекст";
        let (fm, body) = KnowledgeBase::extract_frontmatter(crlf);
        assert_eq!(fm.get("id").map(String::as_str), Some("b"));
        assert_eq!(body, "Текст");

        let bom = "\u{feff}---\nid: c\n---\nТело";
        let (fm, body) = KnowledgeBase::extract_frontmatter(bom);
        assert_eq!(fm.get("id").map(String::as_str), Some("c"));
        assert_eq!(body, "Тело");

        // Обрезанный файл без закрывающего маркера не паникует
        let truncated = "---\nid: d";
        let (fm, body) = KnowledgeBase::extract_frontmatter(truncated);
        assert!(fm.is_empty());
        assert_eq!(body, "id: d");

        let plain = "Просто текст без frontmatter";
        let (fm, body) = KnowledgeBase::extract_frontmatter(plain);
        assert!(fm.is_empty());
        assert_eq!(body, plain);
    }
}
